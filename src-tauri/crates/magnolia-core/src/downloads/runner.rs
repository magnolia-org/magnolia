//! moves every download along, once a second while there are any.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::queue::pick_active;
use super::remote::{RemoteDownload, RemoteState};
use super::{Download, DownloadState};
use crate::extensions::debrid::{DebridFile, DebridTorrent};
use crate::files::is_video_file;
use crate::Core;

const ROUND: Duration = Duration::from_secs(1);
const SAVE_INTERVAL: Duration = Duration::from_secs(30);
/// without a new byte for this long, others get a turn too.
const STALLED_AFTER: Duration = Duration::from_secs(60);
/// a debrid service is asked again after this, until it failed too often in a row.
const RETRY_AFTER: Duration = Duration::from_secs(15);
const MAX_ATTEMPTS: u32 = 5;

/// how fast a download is, smoothed since pieces arrive in bursts.
#[derive(Default)]
pub(super) struct Speed {
    bytes_per_second: f64,
    last: Option<(Instant, u64)>,
    moved_at: Option<Instant>,
    /// tries that brought nothing new
    pub failed_attempts: u32,
    pub failed_at: Option<Instant>,
}

impl Speed {
    const SMOOTHING: f64 = 0.25;

    pub fn bytes_per_second(&self) -> u64 {
        self.bytes_per_second as u64
    }

    fn update(&mut self, now: Instant, bytes: u64) {
        let (before, bytes_before) = self.last.replace((now, bytes)).unwrap_or((now, bytes));
        let seconds = now.duration_since(before).as_secs_f64();
        if bytes > bytes_before {
            self.moved_at = Some(now);
            self.failed_attempts = 0;
        }
        if seconds > 0.0 {
            let current = bytes.saturating_sub(bytes_before) as f64 / seconds;
            self.bytes_per_second += (current - self.bytes_per_second) * Self::SMOOTHING;
        }
    }

    fn is_stalled(&self, now: Instant) -> bool {
        self.moved_at.is_some_and(|moved| now.duration_since(moved) > STALLED_AFTER)
    }
}

impl Core {
    /// runs as long as the app does.
    pub async fn run_downloads(self: Arc<Self>) {
        let mut saved_at = Instant::now();
        loop {
            self.move_downloads().await;
            self.downloads.publish();
            if saved_at.elapsed() > SAVE_INTERVAL {
                self.downloads.save_progress();
                saved_at = Instant::now();
            }
            let changed = self.downloads.changed.notified();
            let is_idle = self.downloads.queue.read(|all| all.iter().all(|download| download.state != DownloadState::Queued));
            if is_idle {
                changed.await;
            } else {
                let _ = tokio::time::timeout(ROUND, changed).await;
            }
        }
    }

    async fn move_downloads(&self) {
        let all = self.downloads.queue.read(<[Download]>::to_vec);
        let now = Instant::now();
        let active = {
            let mut live = self.downloads.live.lock().unwrap();
            let stalled = live.iter().filter(|(_, live)| live.speed.is_stalled(now)).map(|(id, _)| id.clone()).collect();
            let active = if self.downloads.is_offline() { HashSet::new() } else { pick_active(&all, &stalled) };
            // a paused one still has to stop its request
            live.retain(|id, live| {
                live.remote.is_some()
                    || all.iter().any(|download| download.id == *id && download.state == DownloadState::Queued)
            });
            for id in &active {
                let live = live.entry(id.clone()).or_default();
                // the wait for its first byte counts too
                live.speed.moved_at.get_or_insert(now);
            }
            for (id, live) in live.iter_mut() {
                live.active = active.contains(id);
            }
            active
        };

        let unfinished = self.downloads.unfinished_torrents();
        let active_torrents: Vec<_> =
            all.iter().filter(|download| active.contains(&download.id)).filter_map(Download::torrent_file).collect();
        self.torrents.sync_downloads(&active_torrents, &unfinished).await;
        let slowed = self.torrents.share_connection(self.downloads.streams_elsewhere.load(Ordering::Relaxed));

        for download in all.iter().filter(|download| !download.is_done()) {
            if download.client.is_none() {
                self.follow_torrent(download).await;
            } else {
                self.follow_remote(download, active.contains(&download.id), slowed).await;
            }
        }
    }

    /// also for one that isn't active, since watching it downloads it too.
    async fn follow_torrent(&self, download: &Download) {
        // a failed one waits until the user tries again
        let Some(source) = download.torrent_file().filter(|_| download.state != DownloadState::Failed) else { return };
        let Some(file) = self.torrents.file_download(&source) else { return };
        if let Some(error) = file.error.filter(|_| download.state == DownloadState::Queued) {
            log::error!("the download of {} stopped: {error}", download.id);
            self.downloads.queue.fail(&download.id, error);
            self.downloads.wake();
            return;
        }
        let Some(bytes) = file.bytes else { return };
        if !file.path.exists() {
            self.torrents.restart_download(&source).await;
            return;
        }
        self.record(download, bytes, file.size, Some(file.peers));
        if bytes >= file.size && file.size > 0 {
            let name = file.path.file_name().map(|name| name.to_string_lossy().into_owned());
            self.keep(download, file.path, name, link_or_copy).await;
        }
    }

    async fn follow_remote(&self, download: &Download, is_active: bool, slowed: bool) {
        let running = self.downloads.live.lock().unwrap().get(&download.id).and_then(|live| live.remote.clone());
        let Some(remote) = running else {
            if is_active {
                self.start_remote(download);
            }
            return;
        };
        if !is_active {
            remote.stop().await;
            self.set_remote(&download.id, None);
            return;
        }
        remote.slow_down(slowed);
        if let Some((bytes, size)) = remote.progress() {
            self.record(download, bytes, size, None);
        }
        match remote.state() {
            RemoteState::Running => {}
            RemoteState::Done => {
                self.set_remote(&download.id, None);
                let file = self.downloads.partial_file(download);
                self.keep(download, file, None, |from, to| std::fs::rename(from, to)).await;
            }
            RemoteState::Interrupted(error) => self.retry_remote(download, error),
        }
    }

    fn start_remote(&self, download: &Download) {
        let waits = self.downloads.live.lock().unwrap().get(&download.id).is_some_and(|live| {
            live.speed.failed_at.is_some_and(|failed| failed.elapsed() < RETRY_AFTER)
        });
        let Some(client) = download.client.clone().filter(|_| !waits) else { return };
        let extensions = self.extensions.clone();
        let is_movie = download.media_type == "movie";
        let file = DebridFile {
            torrent: DebridTorrent {
                magnet: download.magnet_link.clone(),
                season: (!is_movie).then_some(download.season),
                episode: (!is_movie).then_some(download.episode),
                media_type: Some(download.media_type.clone()),
            },
            file_id: Some(download.file_index as i64),
            file_name: None,
        };
        let find_url = async move { extensions.resolve_debrid_stream(&client, file).await };
        let remote = RemoteDownload::start(find_url, self.downloads.partial_file(download));
        self.set_remote(&download.id, Some(remote));
    }

    fn retry_remote(&self, download: &Download, error: String) {
        log::warn!("the download of {} was interrupted: {error}", download.id);
        self.set_remote(&download.id, None);
        let attempts = {
            let mut live = self.downloads.live.lock().unwrap();
            let Some(live) = live.get_mut(&download.id) else { return };
            live.speed.failed_at = Some(Instant::now());
            live.speed.failed_attempts += 1;
            live.speed.failed_attempts
        };
        if attempts >= MAX_ATTEMPTS {
            self.downloads.queue.fail(&download.id, error);
            // the user can try again right away
            self.downloads.live.lock().unwrap().remove(&download.id);
        }
    }

    fn set_remote(&self, id: &str, remote: Option<Arc<RemoteDownload>>) {
        if let Some(live) = self.downloads.live.lock().unwrap().get_mut(id) {
            live.remote = remote;
        }
    }

    fn record(&self, download: &Download, bytes: u64, size: u64, peers: Option<usize>) {
        self.downloads.queue.set_progress(&download.id, bytes, size);
        if let Some(live) = self.downloads.live.lock().unwrap().get_mut(&download.id) {
            live.speed.update(Instant::now(), bytes);
            live.peers = peers;
        }
    }

    /// moves a complete file to the folder of its title.
    async fn keep(
        &self,
        download: &Download,
        from: PathBuf,
        original_name: Option<String>,
        move_file: fn(&Path, &Path) -> std::io::Result<()>,
    ) {
        let file = Path::new(&download.folder()).join(format!("{}.{}", download.id, video_extension(&from)));
        let target = self.downloads.dir.join(&file);
        let moved = tokio::task::spawn_blocking(move || move_file(&from, &target)).await;
        match moved.unwrap_or_else(|e| Err(std::io::Error::other(e))) {
            Ok(()) => {
                log::info!("downloaded {}", download.id);
                self.downloads.queue.finish(&download.id, file, original_name);
            }
            Err(e) => {
                log::error!("failed to keep the download of {}: {e}", download.id);
                self.downloads.queue.fail(&download.id, format!("The finished file couldn't be saved: {e}"));
            }
        }
        // another round lets go of the torrent
        self.downloads.wake();
    }
}

/// a debrid file has no name of its own. the player looks at the content anyway.
fn video_extension(path: &Path) -> String {
    let name = path.to_string_lossy();
    let extension = path.extension().map(|extension| extension.to_string_lossy().to_lowercase());
    extension.filter(|_| is_video_file(&name)).unwrap_or_else(|| "mkv".to_string())
}

/// the torrent may still need its own copy, which takes no extra space as a link.
fn link_or_copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_file(to);
    std::fs::hard_link(from, to).or_else(|_| {
        // so a copy that breaks off never looks complete
        let partial = to.with_extension("copy");
        std::fs::copy(from, &partial)?;
        std::fs::rename(partial, to)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_without_news_is_stalled() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut speed = Speed::default();
        speed.update(start, 0);
        speed.update(after(1), 1000);
        assert_eq!(speed.bytes_per_second(), 250);
        assert!(!speed.is_stalled(after(30)));

        speed.update(after(90), 1000);
        assert!(speed.is_stalled(after(90)));
        speed.update(after(91), 2000);
        assert!(!speed.is_stalled(after(91)));
    }

    #[test]
    fn a_kept_file_outlives_the_torrent() {
        let dir = tempfile::tempdir().unwrap();
        let (torrent, kept) = (dir.path().join("a.mp4"), dir.path().join("kept.mp4"));
        std::fs::write(&torrent, "video").unwrap();
        std::fs::write(&kept, "an older one").unwrap();
        link_or_copy(&torrent, &kept).unwrap();
        std::fs::remove_file(&torrent).unwrap();
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "video");
        assert_eq!((video_extension(&kept), video_extension(Path::new("a.part"))), ("mp4".into(), "mkv".into()));
    }
}
