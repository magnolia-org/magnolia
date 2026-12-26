//! serves torrent files over http on this computer, so mpv can seek in unfinished downloads.

use anyhow::{Context, Result};
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::StreamExt;
use librqbit::api::TorrentIdOrHash;
use librqbit::{ManagedTorrent, Session};
use std::future::Future;
use std::io::SeekFrom;
use std::net::{Ipv4Addr, SocketAddr};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use super::cancellation::{FileTasks, SessionFile};
use super::prefetch::{HEAD_BYTES, TAIL_BYTES};
use super::status::{downloaded_parts, file_path};

/// each read looks its piece up again, so small ones would slow the player down.
const CHUNK_BYTES: usize = 256 * 1024;

/// ends the address of what is on the disk already.
const DOWNLOADED: &str = "downloaded";

pub(super) struct StreamServer {
    address: SocketAddr,
    /// part of every url. any website can send requests to this computer, and without this it
    /// could guess the rest.
    secret: String,
    saved_files: Arc<Mutex<Vec<PathBuf>>>,
}

#[derive(Clone)]
struct ServerState {
    session: Arc<Session>,
    /// the newest request of each file
    requests: Arc<FileTasks>,
    resume_points: Arc<FileTasks>,
    /// downloaded files that were played, which the url names by their position
    saved_files: Arc<Mutex<Vec<PathBuf>>>,
}

impl StreamServer {
    pub async fn start(session: Arc<Session>, resume_points: Arc<FileTasks>) -> Result<Self> {
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .context("failed to start the streaming server")?;
        let saved_files = Arc::<Mutex<Vec<PathBuf>>>::default();
        let server =
            Self { address: listener.local_addr()?, secret: random_secret()?, saved_files: saved_files.clone() };

        let router = Router::new()
            .route(&format!("/{}/{{session_id}}/{{file_index}}", server.secret), get(serve_file))
            .route(&format!("/{}/{{session_id}}/{{file_index}}/{DOWNLOADED}", server.secret), get(serve_downloaded))
            .route(&format!("/{}/saved/{{index}}", server.secret), get(serve_saved_file))
            .with_state(ServerState { session, requests: Arc::default(), resume_points, saved_files });
        tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, router).await {
                log::error!("the streaming server stopped: {e}");
            }
        });
        Ok(server)
    }

    pub fn url(&self, file: SessionFile) -> String {
        format!("http://{}/{}/{}/{}", self.address, self.secret, file.session_id, file.file_index)
    }

    pub fn serves(&self, url: &str) -> bool {
        url.starts_with(&format!("http://{}/", self.address))
    }

    /// an address for reading along without making the torrent download anything, or slowing down
    /// the player that reads from `url`.
    pub fn downloaded_url(&self, url: &str) -> String {
        if self.serves(url) && !url.contains("/saved/") {
            format!("{url}/{DOWNLOADED}")
        } else {
            url.to_string()
        }
    }

    /// the torrent's file that an address from `url` plays.
    pub fn file_of(&self, url: &str) -> Option<SessionFile> {
        let rest = url.strip_prefix(&format!("http://{}/{}/", self.address, self.secret))?;
        let (session_id, file_index) = rest.split_once('/')?;
        Some(SessionFile { session_id: session_id.parse().ok()?, file_index: file_index.parse().ok()? })
    }

    pub fn saved_file_url(&self, path: PathBuf) -> String {
        let mut files = self.saved_files.lock().unwrap();
        let index = files.iter().position(|known| *known == path).unwrap_or_else(|| {
            files.push(path);
            files.len() - 1
        });
        format!("http://{}/{}/saved/{index}", self.address, self.secret)
    }
}

fn random_secret() -> Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random numbers available: {e}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

async fn serve_file(
    Path((session_id, file_index)): Path<(usize, usize)>,
    State(state): State<ServerState>,
    headers: HeaderMap,
) -> Response {
    let file = SessionFile { session_id, file_index };
    let Some(torrent) = state.session.get(TorrentIdOrHash::Id(session_id)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(size) = file_size(&torrent, file_index) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let requested = match RequestedPart::read(&headers, size) {
        Ok(requested) => requested,
        Err(refusal) => return refusal,
    };
    let start = requested.range.start;

    // mpv makes a new request on every seek, but the old one can linger, and every open stream
    // gets its share of the download. ending it leaves everything to the new position.
    let replaced = state.requests.replace(file);
    let reads_middle = start >= HEAD_BYTES && start + TAIL_BYTES < size;
    if reads_middle {
        state.resume_points.cancel(file);
    }

    let reader = match open_reader(torrent, file_index, start).await {
        Ok(reader) => reader,
        Err(e) => {
            log::error!("failed to serve file {file_index} of torrent {session_id}: {e:#}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    requested.respond(reader, replaced.cancelled_owned())
}

/// what is on the disk already, up to the first gap.
async fn serve_downloaded(
    Path((session_id, file_index)): Path<(usize, usize)>,
    State(state): State<ServerState>,
    headers: HeaderMap,
) -> Response {
    let Some(torrent) = state.session.get(TorrentIdOrHash::Id(session_id)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(size) = file_size(&torrent, file_index) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut requested = match RequestedPart::read(&headers, size) {
        Ok(requested) => requested,
        Err(refusal) => return refusal,
    };
    let start = requested.range.start;
    let parts = downloaded_parts(&torrent, file_index).unwrap_or_default();
    let Some((_, end)) = parts.into_iter().find(|(from, to)| (*from..*to).contains(&start)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    requested.range.end = requested.range.end.min(end);
    if requested.range != (0..size) {
        requested.status = StatusCode::PARTIAL_CONTENT;
    }
    match open_from_disk(&torrent, file_index, start).await {
        Ok(file) => requested.respond(file, std::future::pending()),
        Err(e) => {
            log::warn!("failed to read what is downloaded of file {file_index}: {e:#}");
            StatusCode::NOT_FOUND.into_response()
        }
    }
}

/// a finished download, straight from the disk.
async fn serve_saved_file(Path(index): Path<usize>, State(state): State<ServerState>, headers: HeaderMap) -> Response {
    let path = state.saved_files.lock().unwrap().get(index).cloned();
    let Some(path) = path else { return StatusCode::NOT_FOUND.into_response() };
    let opened = async {
        let file = tokio::fs::File::open(&path).await?;
        let size = file.metadata().await?.len();
        std::io::Result::Ok((file, size))
    };
    let (mut file, size) = match opened.await {
        Ok(opened) => opened,
        Err(e) => {
            log::error!("failed to open the downloaded file {}: {e}", path.display());
            return StatusCode::NOT_FOUND.into_response();
        }
    };
    let requested = match RequestedPart::read(&headers, size) {
        Ok(requested) => requested,
        Err(refusal) => return refusal,
    };
    if let Err(e) = file.seek(SeekFrom::Start(requested.range.start)).await {
        log::error!("failed to seek in {}: {e}", path.display());
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    requested.respond(file, std::future::pending())
}

/// the part of a file a request asks for.
struct RequestedPart {
    status: StatusCode,
    range: Range<u64>,
    size: u64,
}

impl RequestedPart {
    /// fails with the answer to a request for something outside of the file.
    #[allow(clippy::result_large_err)]
    fn read(headers: &HeaderMap, size: u64) -> Result<Self, Response> {
        let requested = headers.get(header::RANGE).and_then(|range| range.to_str().ok());
        match parse_range(requested, size) {
            RequestedRange::Everything => Ok(Self { status: StatusCode::OK, range: 0..size, size }),
            RequestedRange::Part(range) => Ok(Self { status: StatusCode::PARTIAL_CONTENT, range, size }),
            RequestedRange::OutOfBounds => {
                let content_range = [(header::CONTENT_RANGE, format!("bytes */{size}"))];
                Err((StatusCode::RANGE_NOT_SATISFIABLE, content_range).into_response())
            }
        }
    }

    /// sends the part from a reader that is already where it starts, until `stop` is done.
    fn respond(self, reader: impl AsyncRead + Send + 'static, stop: impl Future<Output = ()> + Send + 'static) -> Response {
        let Self { status, range, size } = self;
        let length = range.end - range.start;
        let chunks = ReaderStream::with_capacity(reader.take(length), CHUNK_BYTES);
        let mut response = Response::new(Body::from_stream(chunks.take_until(stop)));
        *response.status_mut() = status;
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static("video/x-matroska"));
        headers.insert(header::ACCEPT_RANGES, header::HeaderValue::from_static("bytes"));
        headers.insert(header::CONTENT_LENGTH, length.into());
        if status == StatusCode::PARTIAL_CONTENT {
            let content_range = format!("bytes {}-{}/{size}", range.start, range.end - 1);
            headers.insert(header::CONTENT_RANGE, content_range.parse().expect("digits are valid in a header"));
        }
        response
    }
}

fn file_size(torrent: &ManagedTorrent, file_index: usize) -> Option<u64> {
    torrent.with_metadata(|metadata| metadata.file_infos.get(file_index).map(|file| file.len)).ok()?
}

/// reads through the torrent, which waits for missing pieces. a finished torrent can refuse that,
/// and its file is read from the disk instead.
async fn open_reader(
    torrent: Arc<ManagedTorrent>,
    file_index: usize,
    start: u64,
) -> Result<Box<dyn AsyncRead + Send + Unpin>> {
    match torrent.clone().stream(file_index).await {
        Ok(mut stream) => {
            stream.seek(SeekFrom::Start(start)).await?;
            Ok(Box::new(stream))
        }
        Err(e) => {
            log::warn!("failed to stream file {file_index}, reading it from the disk: {e:#}");
            Ok(Box::new(open_from_disk(&torrent, file_index, start).await?))
        }
    }
}

async fn open_from_disk(torrent: &ManagedTorrent, file_index: usize, start: u64) -> Result<tokio::fs::File> {
    let mut file = tokio::fs::File::open(file_path(torrent, file_index)?).await?;
    file.seek(SeekFrom::Start(start)).await?;
    Ok(file)
}

#[derive(Debug, PartialEq)]
enum RequestedRange {
    Everything,
    Part(Range<u64>),
    OutOfBounds,
}

/// reads a `Range` header: "bytes=0-99", "bytes=100-" or "bytes=-100" for the last hundred. ones
/// that make no sense, or ask for several parts, are answered with the whole file, as http allows.
fn parse_range(header: Option<&str>, size: u64) -> RequestedRange {
    let bounds = header.and_then(|header| header.trim().strip_prefix("bytes=")?.split_once('-'));
    let Some((first, last)) = bounds else { return RequestedRange::Everything };

    let range = match (first.trim().parse::<u64>(), last.trim().parse::<u64>()) {
        (Ok(first), Ok(last)) if first <= last => first..last.saturating_add(1).min(size),
        (Ok(first), Err(_)) if last.trim().is_empty() => first..size,
        (Err(_), Ok(count)) if first.trim().is_empty() => size.saturating_sub(count)..size,
        _ => return RequestedRange::Everything,
    };
    if range.is_empty() {
        RequestedRange::OutOfBounds
    } else {
        RequestedRange::Part(range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_stay_inside_the_file() {
        let part = |range| RequestedRange::Part(range);
        assert_eq!(parse_range(Some("bytes=0-99"), 1000), part(0..100));
        assert_eq!(parse_range(Some("bytes=100-"), 1000), part(100..1000));
        assert_eq!(parse_range(Some("bytes=-100"), 1000), part(900..1000));
        assert_eq!(parse_range(Some("bytes=-5000"), 1000), part(0..1000));
        assert_eq!(parse_range(Some("bytes=900-5000"), 1000), part(900..1000));
        assert_eq!(parse_range(Some("bytes=5-18446744073709551615"), 1000), part(5..1000));
    }

    #[test]
    fn ranges_past_the_end_are_refused() {
        for header in ["bytes=1000-", "bytes=1000-2000", "bytes=-0"] {
            assert_eq!(parse_range(Some(header), 1000), RequestedRange::OutOfBounds, "{header}");
        }
        assert_eq!(parse_range(Some("bytes=0-"), 0), RequestedRange::OutOfBounds);
    }

    #[test]
    fn odd_ranges_get_the_whole_file() {
        for header in ["bytes=9-3", "bytes=a-b", "bytes=-", "bytes=0-1,5-6", "items=0-1", "bytes"] {
            assert_eq!(parse_range(Some(header), 1000), RequestedRange::Everything, "{header}");
        }
        assert_eq!(parse_range(None, 1000), RequestedRange::Everything);
    }

    #[tokio::test]
    async fn only_downloaded_parts_are_read_along() {
        const PIECE: usize = 16 * 1024;
        let source = tempfile::tempdir().unwrap();
        let content: Vec<u8> = (0..PIECE * 8).map(|index| (index / 100 % 251) as u8 + 1).collect();
        let path = source.path().join("movie.mkv");
        std::fs::write(&path, &content).unwrap();
        let options = librqbit::CreateTorrentOptions { piece_length: Some(PIECE as u32), ..Default::default() };
        let torrent = librqbit::create_torrent(&path, options, &librqbit::spawn_utils::BlockingSpawner::new(1)).await.unwrap();

        // the third piece is missing
        let folder = tempfile::tempdir().unwrap();
        let mut incomplete = content.clone();
        incomplete[PIECE * 2..PIECE * 3].fill(0);
        std::fs::write(folder.path().join("movie.mkv"), incomplete).unwrap();
        let options = librqbit::SessionOptions { dht: None, ..Default::default() };
        let session = Session::new_with_opts(folder.path().to_path_buf(), options).await.unwrap();
        let options = librqbit::AddTorrentOptions {
            overwrite: true,
            output_folder: Some(folder.path().to_string_lossy().into_owned()),
            ..Default::default()
        };
        let added = session.add_torrent(librqbit::AddTorrent::from_bytes(torrent.as_bytes().unwrap()), Some(options));
        let added = added.await.unwrap().into_handle().unwrap();
        added.wait_until_initialized().await.unwrap();

        let server = StreamServer::start(session, Arc::default()).await.unwrap();
        let url = server.url(SessionFile { session_id: added.id(), file_index: 0 });
        let get = async |range: &str| {
            let request = reqwest::Client::new().get(server.downloaded_url(&url)).header("range", range);
            let response = request.send().await.unwrap();
            (response.status().as_u16(), response.bytes().await.unwrap())
        };
        let (status, body) = get("bytes=0-").await;
        assert_eq!((status, &body[..]), (206, &content[..PIECE * 2]));
        assert_eq!(get(&format!("bytes={}-", PIECE * 2 + 5)).await.0, 404);
        assert_eq!(get(&format!("bytes={}-", PIECE * 7 + 5)).await, (206, content[PIECE * 7 + 5..].to_vec().into()));

        let file = server.file_of(&url).unwrap();
        assert_eq!((file.session_id, file.file_index), (added.id(), 0));

        let saved = server.saved_file_url(path);
        assert!(server.file_of(&saved).is_none());
        assert_eq!(server.downloaded_url(&saved), saved);
        assert_eq!(server.downloaded_url("https://example.com/a"), "https://example.com/a");
    }
}
