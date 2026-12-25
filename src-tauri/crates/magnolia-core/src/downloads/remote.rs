//! downloading a file a debrid service has.

use futures_util::StreamExt;
use reqwest::{header, StatusCode};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio_util::sync::CancellationToken;

use crate::net;
use crate::torrent::downloads::SHARE_WHILE_STREAMING;

/// a server that says nothing for this long has gone away.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq)]
pub(super) enum RemoteState {
    Running,
    Done,
    /// it may work the next time
    Interrupted(String),
}

/// one attempt at getting a file, continuing the one before it.
pub(super) struct RemoteDownload {
    downloaded: AtomicU64,
    size: AtomicU64,
    slowed: AtomicBool,
    state: Mutex<RemoteState>,
    canceled: CancellationToken,
    /// done once nothing writes to the file anymore
    stopped: CancellationToken,
}

impl RemoteDownload {
    /// `find_url` asks the service, since its links don't last.
    pub fn start(
        find_url: impl Future<Output = Result<String, String>> + Send + 'static,
        partial_file: PathBuf,
    ) -> Arc<Self> {
        let download = Arc::new(Self {
            downloaded: AtomicU64::default(),
            size: AtomicU64::default(),
            slowed: AtomicBool::default(),
            state: Mutex::new(RemoteState::Running),
            canceled: CancellationToken::new(),
            stopped: CancellationToken::new(),
        });
        let running = download.clone();
        tokio::spawn(async move {
            let fetch = async { running.fetch(&find_url.await?, &partial_file).await };
            let result = tokio::select! {
                result = fetch => result,
                _ = running.canceled.cancelled() => Err("canceled".to_string()),
            };
            *running.state.lock().unwrap() = match result {
                Ok(()) => RemoteState::Done,
                Err(e) => RemoteState::Interrupted(e),
            };
            running.stopped.cancel();
        });
        download
    }

    pub async fn stop(&self) {
        self.canceled.cancel();
        self.stopped.cancelled().await;
    }

    pub fn slow_down(&self, slowed: bool) {
        self.slowed.store(slowed, Ordering::Relaxed);
    }

    pub fn state(&self) -> RemoteState {
        self.state.lock().unwrap().clone()
    }

    /// how many bytes are there, and how many there will be. none until the server said so.
    pub fn progress(&self) -> Option<(u64, u64)> {
        let size = self.size.load(Ordering::Relaxed);
        (size > 0).then(|| (self.downloaded.load(Ordering::Relaxed), size))
    }

    async fn fetch(&self, url: &str, partial_file: &Path) -> Result<(), String> {
        if !net::is_web_url(url) {
            return Err("the service sent no web address".to_string());
        }
        let on_disk = tokio::fs::metadata(partial_file).await.map_or(0, |file| file.len());
        let client = reqwest::Client::builder().read_timeout(READ_TIMEOUT).build().map_err(net::describe)?;
        let request = client.get(url).header(header::RANGE, format!("bytes={on_disk}-"));
        let response = request.send().await.map_err(net::describe)?;

        if response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            // either all of it is there, or the file has changed
            let size = total_size(response.headers());
            if size == Some(on_disk) && on_disk > 0 {
                return Ok(());
            }
            let _ = tokio::fs::remove_file(partial_file).await;
            return Err("the file has changed".to_string());
        }
        let response = response.error_for_status().map_err(net::describe)?;
        // a server that ignores the range starts over
        let continues = response.status() == StatusCode::PARTIAL_CONTENT;
        let start = if continues { on_disk } else { 0 };
        let size = start + response.content_length().ok_or("the server doesn't say how large the file is")?;
        self.downloaded.store(start, Ordering::Relaxed);
        self.size.store(size, Ordering::Relaxed);

        let mut options = tokio::fs::OpenOptions::new();
        options.create(true).write(true).append(continues).truncate(!continues);
        let file = options.open(partial_file).await.map_err(|e| e.to_string())?;
        let mut file = BufWriter::new(file);
        let written = self.write_all(response, &mut file).await;
        // also after a lost connection, so the next attempt continues from there
        file.flush().await.map_err(|e| e.to_string())?;
        written?;
        match self.downloaded.load(Ordering::Relaxed) == size {
            true => Ok(()),
            false => Err("the server stopped early".to_string()),
        }
    }

    async fn write_all(&self, response: reqwest::Response, file: &mut (impl AsyncWriteExt + Unpin)) -> Result<(), String> {
        let mut chunks = response.bytes_stream();
        while let Some(chunk) = chunks.next().await {
            let started = Instant::now();
            let chunk = chunk.map_err(net::describe)?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            self.downloaded.fetch_add(chunk.len() as u64, Ordering::Relaxed);
            if self.slowed.load(Ordering::Relaxed) {
                let share = f64::from(SHARE_WHILE_STREAMING.get());
                let due = Duration::from_secs_f64(chunk.len() as f64 / share);
                tokio::time::sleep(due.saturating_sub(started.elapsed())).await;
            }
        }
        Ok(())
    }
}

/// the size in "bytes */1234".
fn total_size(headers: &header::HeaderMap) -> Option<u64> {
    headers.get(header::CONTENT_RANGE)?.to_str().ok()?.rsplit('/').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;
    use axum::response::{IntoResponse, Response};
    use axum::routing::get;

    const CONTENT: &[u8] = b"a rather short film";

    async fn film(headers: HeaderMap) -> Response {
        let range = headers[header::RANGE].to_str().unwrap();
        let start: usize = range.trim_start_matches("bytes=").trim_end_matches('-').parse().unwrap();
        if start >= CONTENT.len() {
            let size = [(header::CONTENT_RANGE, format!("bytes */{}", CONTENT.len()))];
            return (StatusCode::RANGE_NOT_SATISFIABLE, size).into_response();
        }
        (StatusCode::PARTIAL_CONTENT, &CONTENT[start..]).into_response()
    }

    async fn whole_film() -> &'static [u8] {
        CONTENT
    }

    async fn download(path: &str, partial_file: &Path) -> RemoteState {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}{path}", listener.local_addr().unwrap());
        let router = axum::Router::new().route("/film", get(film)).route("/whole", get(whole_film));
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let download = RemoteDownload::start(async { Ok(url) }, partial_file.to_path_buf());
        download.stopped.cancelled().await;
        download.state()
    }

    #[tokio::test]
    async fn an_interrupted_download_continues() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("film.part");
        std::fs::write(&file, &CONTENT[..7]).unwrap();
        assert_eq!(download("/film", &file).await, RemoteState::Done);
        assert_eq!(std::fs::read(&file).unwrap(), CONTENT);

        // nothing is left to get
        assert_eq!(download("/film", &file).await, RemoteState::Done);
        assert_eq!(std::fs::read(&file).unwrap(), CONTENT);
    }

    #[tokio::test]
    async fn a_server_without_ranges_starts_over() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("film.part");
        std::fs::write(&file, "something else").unwrap();
        assert_eq!(download("/whole", &file).await, RemoteState::Done);
        assert_eq!(std::fs::read(&file).unwrap(), CONTENT);
        assert!(matches!(download("/missing", &file).await, RemoteState::Interrupted(_)));
    }
}
