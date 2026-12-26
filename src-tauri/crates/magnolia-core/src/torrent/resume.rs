//! downloads the part of a file where playback resumes, before the player gets there.

use librqbit::ManagedTorrent;
use std::io::SeekFrom;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncSeekExt;

use super::cancellation::{FileTasks, SessionFile};
use super::prefetch::Prefetch;
use super::status::{downloaded_parts, with_file};
use super::time_index::TimeIndexes;

/// how long the part is held once it is there, for the player to take over.
const HOLD_TIME: Duration = Duration::from_secs(45);
const POLL_INTERVAL: Duration = Duration::from_millis(200);
/// how much is downloaded at once around the resume point.
const MIN_WINDOW_BYTES: u64 = 24 * 1024 * 1024;
const MAX_WINDOW_BYTES: u64 = 96 * 1024 * 1024;
/// the player starts reading at the last whole picture before the resume point.
const GUESS_MARGIN_BYTES: u64 = 2 * 1024 * 1024;
/// seconds of video that have to be there before it starts.
const MIN_AHEAD: f64 = 10.0;
const MAX_AHEAD: f64 = 30.0;

/// where playback resumes in a file that is being opened.
pub(super) struct ResumePoint {
    is_ready: AtomicBool,
}

impl ResumePoint {
    /// has peers fetch that part instead of the start of the file. `fraction` is how far into the
    /// video it is. it ends when the player reads from there itself.
    pub fn start(
        torrent: Arc<ManagedTorrent>,
        file: SessionFile,
        fraction: f64,
        prefetch: Arc<Prefetch>,
        indexes: TimeIndexes,
        tasks: &FileTasks,
    ) -> Arc<Self> {
        let is_needed = (0.01..0.995).contains(&fraction);
        let point = Arc::new(Self { is_ready: AtomicBool::new(!is_needed) });
        if !is_needed {
            return point;
        }
        let cancelled = tasks.replace(file);
        let started = point.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = load(&torrent, file, fraction, &prefetch, &indexes, &started.is_ready) => {}
                _ = cancelled.cancelled() => {}
            }
            // also when it failed, so the player isn't held back forever
            started.is_ready.store(true, Ordering::Relaxed);
        });
        point
    }

    /// whether enough is there to play on without a break.
    pub fn is_ready(&self) -> bool {
        self.is_ready.load(Ordering::Relaxed)
    }
}

/// holding a stream open is enough to have its part downloaded first.
async fn load(
    torrent: &Arc<ManagedTorrent>,
    file: SessionFile,
    fraction: f64,
    prefetch: &Prefetch,
    indexes: &TimeIndexes,
    is_ready: &AtomicBool,
) {
    let Ok(mut stream) = torrent.clone().stream(file.file_index).await else { return };
    let Ok(piece_size) = with_file(torrent, file.file_index, |_, piece_size| piece_size) else { return };
    let size = stream.len();
    let window = (size / 32).clamp(MIN_WINDOW_BYTES, MAX_WINDOW_BYTES);
    stream.set_lookahead(window);
    // only roughly there, since the bitrate varies. the file says where exactly once its index is
    // downloaded
    let guess = ((size as f64 * fraction) as u64).saturating_sub(GUESS_MARGIN_BYTES);
    if stream.seek(SeekFrom::Start(guess)).await.is_err() {
        return;
    }
    while !prefetch.is_done() {
        tokio::time::sleep(POLL_INTERVAL).await;
    }

    if let Some(index) = indexes.get(torrent, file).await {
        loop {
            let needed = index.bytes_from(fraction, seconds_ahead(piece_size, download_speed(torrent)));
            let parts = downloaded_parts(torrent, file.file_index).unwrap_or_default();
            let loaded = parts.iter().find(|(start, end)| (*start..*end).contains(&needed.start));
            let missing = loaded.map_or(needed.start, |(_, end)| *end);
            if missing >= needed.end {
                break;
            }
            // several peers work together on the pieces where a stream is
            stream.set_lookahead(window.max(needed.end - missing));
            if stream.seek(SeekFrom::Start(missing)).await.is_err() {
                return;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }
    is_ready.store(true, Ordering::Relaxed);
    tokio::time::sleep(HOLD_TIME).await;
}

fn download_speed(torrent: &ManagedTorrent) -> u64 {
    torrent.stats().live.map_or(0, |live| live.download_speed.as_bytes())
}

/// the video goes on in whole pieces, so what is there has to last until the next one arrives. they
/// can take twice as long as the speed suggests.
fn seconds_ahead(piece_size: u64, speed: u64) -> f64 {
    let piece_time = piece_size as f64 / speed.max(1) as f64;
    (piece_time * 2.0 + 5.0).clamp(MIN_AHEAD, MAX_AHEAD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_downloads_need_a_bigger_start() {
        const MB: u64 = 1_000_000;
        assert_eq!(seconds_ahead(16 * MB, 32 * MB), 10.0);
        assert_eq!(seconds_ahead(16 * MB, 2 * MB), 21.0);
        assert_eq!(seconds_ahead(16 * MB, 0), 30.0);
    }
}
