//! downloads the parts of a file the player asks for first, before it asks.

use anyhow::Result;
use librqbit::ManagedTorrent;
use std::io::SeekFrom;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

/// the container header.
pub(super) const HEAD_BYTES: u64 = 3 * 1024 * 1024;
/// the seek index, which mkv and most mp4 files keep at their end.
pub(super) const TAIL_BYTES: u64 = 2 * 1024 * 1024;
const PREFETCH_TIMEOUT: Duration = Duration::from_secs(120);
const READ_CHUNK_BYTES: usize = 256 * 1024;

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
