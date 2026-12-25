//! downloads the parts of a file the player asks for first, before it asks.

use anyhow::Result;
use librqbit::ManagedTorrent;
use std::io::SeekFrom;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use super::cancellation::{FileTasks, SessionFile};

/// the container header.
pub(super) const HEAD_BYTES: u64 = 3 * 1024 * 1024;
/// the seek index, which mkv and most mp4 files keep at their end.
pub(super) const TAIL_BYTES: u64 = 2 * 1024 * 1024;
const PREFETCH_TIMEOUT: Duration = Duration::from_secs(120);
const READ_CHUNK_BYTES: usize = 256 * 1024;

/// how long the resume point is held when the player never gets there.
const RESUME_HINT_TIMEOUT: Duration = Duration::from_secs(45);
const RESUME_HINT_MIN_BYTES: u64 = 24 * 1024 * 1024;
const RESUME_HINT_MAX_BYTES: u64 = 96 * 1024 * 1024;
/// the player starts reading at the last whole picture before the resume point.
const RESUME_HINT_MARGIN_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
enum FilePart {
    Head,
    Tail,
}

/// reads a file's head and tail, which moves them to the front of the download queue. opening the
/// file would otherwise wait for them one after the other.
pub(super) struct Prefetch {
    parts_left: AtomicUsize,
}

impl Prefetch {
    pub fn start(torrent: &Arc<ManagedTorrent>, file_index: usize) -> Arc<Self> {
        let parts = [FilePart::Head, FilePart::Tail];
        let prefetch = Arc::new(Self { parts_left: AtomicUsize::new(parts.len()) });
        for part in parts {
            let torrent = torrent.clone();
            let prefetch = prefetch.clone();
            tokio::spawn(async move {
                match tokio::time::timeout(PREFETCH_TIMEOUT, read_part(&torrent, file_index, part)).await {
                    Ok(Ok(())) => log::info!("prefetched the {part:?} of file {file_index}"),
                    Ok(Err(e)) => log::warn!("failed to prefetch the {part:?} of file {file_index}: {e:#}"),
                    Err(_) => log::warn!("prefetching the {part:?} of file {file_index} timed out"),
                }
                // also when it failed, so the player isn't held back forever
                prefetch.parts_left.fetch_sub(1, Ordering::Relaxed);
            });
        }
        prefetch
    }

    pub fn is_done(&self) -> bool {
        self.parts_left.load(Ordering::Relaxed) == 0
    }
}

async fn read_part(torrent: &Arc<ManagedTorrent>, file_index: usize, part: FilePart) -> Result<()> {
    let mut stream = torrent.clone().stream(file_index).await?;
    let size = stream.len();
    let mut remaining = match part {
        FilePart::Head => HEAD_BYTES.min(size),
        FilePart::Tail => {
            let start = size.saturating_sub(TAIL_BYTES);
            stream.seek(SeekFrom::Start(start)).await?;
            size - start
        }
    };
    // only the bytes read here matter, not all that a playing video would need
    stream.set_lookahead(remaining);

    let mut buffer = vec![0; READ_CHUNK_BYTES];
    while remaining > 0 {
        match stream.read(&mut buffer).await? {
            0 => break,
            read => remaining = remaining.saturating_sub(read as u64),
        }
    }
    Ok(())
}

/// has peers fetch the part where playback resumes instead of the start of the file. `fraction`
/// only says roughly where that is, since the bitrate varies, so the window is wide. it hardly
/// starts early, since what lies before that point is never played but would arrive first. holding
/// the stream open is enough to prioritise it. it ends when the player reads from there itself.
pub(super) fn hold_resume_point(
    torrent: Arc<ManagedTorrent>,
    file: SessionFile,
    fraction: f64,
    hints: &FileTasks,
) {
    if !(0.01..0.995).contains(&fraction) {
        return;
    }
    let cancelled = hints.replace(file);
    tokio::spawn(async move {
        let hold = async {
            let Ok(mut stream) = torrent.stream(file.file_index).await else { return };
            let size = stream.len();
            let window = (size / 32).clamp(RESUME_HINT_MIN_BYTES, RESUME_HINT_MAX_BYTES);
            let start = ((size as f64 * fraction) as u64).saturating_sub(RESUME_HINT_MARGIN_BYTES);
            stream.set_lookahead(window);
            if stream.seek(SeekFrom::Start(start)).await.is_ok() {
                std::future::pending::<()>().await;
            }
        };
        tokio::select! {
            _ = hold => {}
            _ = cancelled.cancelled() => {}
            _ = tokio::time::sleep(RESUME_HINT_TIMEOUT) => {}
        }
    });
}
