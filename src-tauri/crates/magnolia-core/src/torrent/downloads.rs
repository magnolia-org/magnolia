//! downloading files of torrents to keep them. they share the session with whatever plays, so an
//! episode that is watched and downloaded at once is only fetched once.

use anyhow::{Context, Result};
use librqbit::{AddTorrent, ManagedTorrent};
use std::collections::HashSet;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::demand::Demand;
use super::status::with_file;
use super::TorrentManager;
use crate::search::magnet;

/// what each download may use while a stream still needs the connection, in bytes per second.
pub(crate) const SHARE_WHILE_STREAMING: NonZeroU32 = NonZeroU32::new(1024 * 1024).unwrap();
/// how long a torrent without peers rests before it is looked up again.
const RETRY_AFTER: Duration = Duration::from_secs(60);

/// one file of a torrent.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TorrentFile {
    pub magnet_link: String,
    pub file_index: usize,
}

impl TorrentFile {
    fn info_hash(&self) -> Option<String> {
        magnet::hex_info_hash(&self.magnet_link)
    }
}

pub struct FileDownload {
    /// verified bytes. none while the torrent still checks what is on the disk
    pub bytes: Option<u64>,
    pub size: u64,
    pub path: PathBuf,
    pub peers: usize,
    /// why the torrent stopped for good, such as a full disk
    pub error: Option<String>,
}

impl TorrentManager {
    /// keeps what was already downloaded of these files, until they are left out.
    pub fn protect_unfinished(&self, unfinished: &[TorrentFile]) {
        let unfinished: HashSet<String> = unfinished.iter().filter_map(TorrentFile::info_hash).collect();
        let mut demand = self.demand.lock().unwrap();
        let before = std::mem::replace(&mut demand.unfinished, unfinished);
        demand.leftovers.extend(before);
    }

    /// downloads exactly the `active` files, next to whatever plays.
    pub async fn sync_downloads(self: &Arc<Self>, active: &[TorrentFile], unfinished: &[TorrentFile]) {
        self.protect_unfinished(unfinished);
        {
            let mut demand = self.demand.lock().unwrap();
            demand.downloads.clear();
            for file in active {
                if let Some(hash) = file.info_hash() {
                    demand.downloads.entry(hash).or_default().insert(file.file_index);
                }
            }
        }
        self.discard_leftovers().await;
        self.settle_all().await;
        for file in active {
            if let Some(info_hash) = file.info_hash().filter(|hash| self.torrent_by_hash(hash).is_none()) {
                self.start_download(info_hash, file.clone());
            }
        }
    }

    pub fn file_download(&self, file: &TorrentFile) -> Option<FileDownload> {
        let torrent = self.torrent_by_hash(&file.info_hash()?)?;
        let stats = torrent.stats();
        let (relative_path, size) =
            with_file(&torrent, file.file_index, |file, _| (file.relative_filename.clone(), file.len)).ok()?;
        Some(FileDownload {
            bytes: stats.file_progress.get(file.file_index).copied(),
            size,
            path: torrent.output_folder().join(relative_path),
            peers: stats.live.as_ref().map_or(0, |live| live.snapshot.peer_stats.live as usize),
            error: stats.error,
        })
    }

    /// lets go of a torrent whose file was deleted, so the next round downloads it again. an open
    /// file still takes what is written to it, but nothing of that can be kept.
    pub async fn restart_download(&self, file: &TorrentFile) {
        let Some(torrent) = file.info_hash().and_then(|hash| self.torrent_by_hash(&hash)) else { return };
        let is_playing = self.demand.lock().unwrap().playing.is_some_and(|playing| playing.session_id == torrent.id());
        if !is_playing {
            log::warn!("a file was deleted during its download, starting over");
            self.remove_from_session(|session_id| session_id == torrent.id()).await;
        }
    }

    /// slows downloads down while something is streamed. `streams_elsewhere` is for videos that
    /// don't come from a torrent. returns whether they are slowed down.
    pub fn share_connection(&self, streams_elsewhere: bool) -> bool {
        let playing = self.demand.lock().unwrap().playing;
        let is_loading = playing.is_some_and(|file| {
            self.session_torrent(file.session_id).is_ok_and(|torrent| !has_file(&torrent, file.file_index))
        });
        let slowed = is_loading || streams_elsewhere;
        for torrent in self.torrents() {
            let is_played = playing.is_some_and(|file| file.session_id == torrent.id());
            if let Some(live) = torrent.live() {
                live.set_download_bps((slowed && !is_played).then_some(SHARE_WHILE_STREAMING));
            }
        }
        slowed
    }

    fn start_download(self: &Arc<Self>, info_hash: String, file: TorrentFile) {
        if !self.starting.lock().unwrap().insert(info_hash.clone()) {
            return;
        }
        let manager = self.clone();
        tokio::spawn(async move {
            if let Err(e) = manager.start_torrent(&file).await {
                log::warn!("a download couldn't start, trying again later: {e:#}");
                tokio::time::sleep(RETRY_AFTER).await;
            }
            manager.starting.lock().unwrap().remove(&info_hash);
        });
    }

    async fn start_torrent(&self, file: &TorrentFile) -> Result<()> {
        let metadata = self.metadata.resolve(&self.session, &file.magnet_link).await?;
        let source = AddTorrent::from_bytes(metadata.bytes);
        let (_, torrent, opening) = self.start_file(source, metadata.seen_peers, file.file_index).await?;
        drop(opening);
        // it may have been canceled by now
        self.settle(&torrent).await;
        Ok(())
    }

    /// frees the space of torrents whose downloads are over, unless they are being watched.
    pub(super) async fn discard_leftovers(&self) {
        let leftovers: Vec<String> = {
            let mut demand = self.demand.lock().unwrap();
            let Demand { leftovers, unfinished, .. } = &mut *demand;
            leftovers.retain(|info_hash| !unfinished.contains(info_hash));
            leftovers.iter().cloned().collect()
        };
        let _deleting = self.deleting.lock().await;
        for info_hash in leftovers {
            if self.demand.lock().unwrap().opening.contains(&info_hash) {
                continue;
            }
            let torrent = self.torrent_by_hash(&info_hash);
            if torrent.as_ref().is_some_and(|torrent| self.demand.lock().unwrap().is_watched(torrent.id())) {
                continue;
            }
            self.demand.lock().unwrap().leftovers.remove(&info_hash);
            if let Some(session_id) = torrent.map(|torrent| torrent.id()) {
                self.remove_from_session(|id| id == session_id).await;
            }
            self.delete_folder(&info_hash).await;
        }
    }

    async fn delete_folder(&self, info_hash: &str) {
        let folder = self.download_dir.join(info_hash);
        if let Err(e) = tokio::fs::remove_dir_all(&folder).await {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("failed to delete {}: {e}", folder.display());
            }
        }
    }

    pub(super) fn torrent_by_hash(&self, info_hash: &str) -> Option<Arc<ManagedTorrent>> {
        self.torrents().into_iter().find(|torrent| torrent.info_hash().as_string() == info_hash)
    }
}

fn has_file(torrent: &ManagedTorrent, file_index: usize) -> bool {
    let size = with_file(torrent, file_index, |file, _| file.len).context("no size");
    torrent.stats().file_progress.get(file_index).is_some_and(|bytes| size.is_ok_and(|size| *bytes >= size))
}
