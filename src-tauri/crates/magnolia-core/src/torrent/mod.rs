//! plays files out of torrents while they download.
//!
//! the ui knows a torrent by its handle, given out once its files are known. only when one of them
//! is played does the torrent join the librqbit session, which numbers it separately.

mod cancellation;
mod cleanup;
mod demand;
pub(crate) mod downloads;
mod metadata;
mod prefetch;
mod server;
mod session;
mod status;

use anyhow::{bail, Context, Result};
use librqbit::api::TorrentIdOrHash;
use librqbit::{torrent_from_bytes, AddTorrent, AddTorrentOptions, AddTorrentResponse, ManagedTorrent, Session, TorrentStatsState};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::files::MediaFile;
use crate::search::{magnet, SearchResult};
use cancellation::{FileTasks, SessionFile};
use demand::{Demand, Warm};
pub use downloads::{FileDownload, TorrentFile};
use metadata::{MetadataStore, TorrentMetadata, METADATA_TIMEOUT};
use prefetch::Prefetch;
use server::StreamServer;
pub use status::{StreamStats, StreamStatus};

const TRACKER_INTERVAL: Duration = Duration::from_secs(5);
/// how long a torrent that was warmed up waits to be played.
const WARM_TIMEOUT: Duration = Duration::from_secs(60);

pub struct TorrentManager {
    session: Arc<Session>,
    download_dir: PathBuf,
    metadata: MetadataStore,
    server: StreamServer,
    /// a handle is a position in this list
    known: Mutex<Vec<KnownTorrent>>,
    demand: Mutex<Demand>,
    /// info hashes of downloads that are being looked up, or wait to be again
    starting: Mutex<HashSet<String>>,
    resume_hints: Arc<FileTasks>,
}

struct KnownTorrent {
    magnet_link: String,
    metadata: Arc<TorrentMetadata>,
    stream: Option<PreparedStream>,
}

struct PreparedStream {
    session_id: usize,
    prefetch: Arc<Prefetch>,
}

impl TorrentManager {
    pub async fn new(data_dir: &Path) -> Result<Self> {
        let download_dir = data_dir.join("torrents");
        std::fs::create_dir_all(&download_dir)?;

        let session = session::start(&download_dir).await?;
        let resume_hints = Arc::new(FileTasks::default());
        Ok(Self {
            server: StreamServer::start(session.clone(), resume_hints.clone()).await?,
            session,
            download_dir,
            metadata: MetadataStore::new(data_dir.join("torrent_metadata")),
            known: Mutex::default(),
            demand: Mutex::default(),
            starting: Mutex::default(),
            resume_hints,
        })
    }

    /// looks up what a torrent holds and returns its handle.
    pub async fn add(&self, magnet_link: &str) -> Result<usize> {
        let position = |known: &[KnownTorrent]| known.iter().position(|torrent| torrent.magnet_link == magnet_link);
        if let Some(handle_id) = position(&self.known.lock().unwrap()) {
            return Ok(handle_id);
        }
        let metadata = Arc::new(self.metadata.resolve(&self.session, magnet_link).await?);

        let mut known = self.known.lock().unwrap();
        // someone else may have looked it up in the meantime
        Ok(position(&known).unwrap_or_else(|| {
            known.push(KnownTorrent { magnet_link: magnet_link.to_string(), metadata, stream: None });
            known.len() - 1
        }))
    }

    pub fn video_files(&self, handle_id: usize) -> Result<Vec<MediaFile>> {
        Ok(self.known_metadata(handle_id)?.video_files.clone())
    }

    /// none when the torrent wasn't opened since the app started.
    pub fn known_file_name(&self, magnet_link: &str, file_index: usize) -> Option<String> {
        let known = self.known.lock().unwrap();
        let torrent = known.iter().find(|torrent| torrent.magnet_link == magnet_link)?;
        torrent.metadata.video_files.iter().find(|file| file.index == file_index).map(|file| file.name.clone())
    }

    pub fn remember_download_links(&self, results: &[SearchResult]) {
        self.metadata.remember_download_links(results);
    }

    /// a magnet for a .torrent file the user picked.
    pub fn import_torrent_file(&self, path: &Path) -> Result<String> {
        self.metadata.import(path)
    }

    /// starts downloading a file so it can be played. `resume_fraction` is how far into the file
    /// playback starts, from 0 to 1.
    pub async fn prepare_stream(&self, handle_id: usize, file_index: usize, resume_fraction: Option<f64>) -> Result<()> {
        // whatever played before doesn't need its resume point anymore
        self.resume_hints.cancel_all();
        let metadata = self.known_metadata(handle_id)?;
        let source = AddTorrent::from_bytes(metadata.bytes.clone());
        let (session_id, torrent) = self.start_file(source, metadata.seen_peers.clone(), file_index).await?;
        self.demand.lock().unwrap().playing = Some(SessionFile { session_id, file_index });
        self.demand.lock().unwrap().warm.take_if(|warm| warm.file.session_id == session_id);
        self.settle_all().await;

        let prefetch = Prefetch::start(&torrent, file_index);
        if let Some(fraction) = resume_fraction {
            let file = SessionFile { session_id, file_index };
            prefetch::hold_resume_point(torrent, file, fraction, &self.resume_hints);
        }
        if let Some(known) = self.known.lock().unwrap().get_mut(handle_id) {
            known.stream = Some(PreparedStream { session_id, prefetch });
        }
        Ok(())
    }

    /// starts a file that will probably be played next, so its peers are connected by then. it is
    /// paused again if that doesn't happen soon.
    pub async fn warm(self: &Arc<Self>, magnet_link: &str, file_index: usize) -> Result<()> {
        let number = {
            let mut demand = self.demand.lock().unwrap();
            demand.warm_ups += 1;
            demand.warm_ups
        };
        let known = {
            let known = self.known.lock().unwrap();
            known.iter().find(|torrent| torrent.magnet_link == magnet_link).map(|torrent| torrent.metadata.clone())
        };
        let (source, seen_peers) = match known {
            Some(metadata) => (AddTorrent::from_bytes(metadata.bytes.clone()), metadata.seen_peers.clone()),
            None => (self.metadata.source(magnet_link)?, Vec::new()),
        };
        let start = tokio::time::timeout(METADATA_TIMEOUT, self.start_file(source, seen_peers, file_index));
        let (session_id, torrent) = start.await.context("timed out while warming up the torrent")??;

        {
            let mut demand = self.demand.lock().unwrap();
            if demand.warm.as_ref().is_some_and(|warm| warm.number > number) {
                return Ok(());
            }
            demand.warm = Some(Warm { file: SessionFile { session_id, file_index }, number });
        }
        self.settle_all().await;
        Prefetch::start(&torrent, file_index);

        let manager = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(WARM_TIMEOUT).await;
            let expired = manager.demand.lock().unwrap().warm.take_if(|warm| warm.number == number);
            if expired.is_some() {
                manager.discard_leftovers().await;
                manager.settle_all().await;
            }
        });
        Ok(())
    }

    /// lets go of the file that was playing.
    pub async fn stop_playing(&self) {
        let was_playing = self.demand.lock().unwrap().playing.take().is_some();
        if was_playing {
            self.discard_leftovers().await;
            self.settle_all().await;
        }
    }

    /// downloads one file of a torrent, next to those that are downloaded to be kept.
    async fn start_file(
        &self,
        source: AddTorrent<'_>,
        seen_peers: Vec<SocketAddr>,
        file_index: usize,
    ) -> Result<(usize, Arc<ManagedTorrent>)> {
        let options = AddTorrentOptions {
            overwrite: true,
            only_files: Some(vec![file_index]),
            // a folder of its own, so its files can be told apart from those of other torrents
            sub_folder: source_hash(&source),
            force_tracker_interval: Some(TRACKER_INTERVAL),
            initial_peers: (!seen_peers.is_empty()).then_some(seen_peers),
            ..Default::default()
        };
        match self.session.add_torrent(source, Some(options)).await? {
            AddTorrentResponse::Added(session_id, torrent) => Ok((session_id, torrent)),
            AddTorrentResponse::AlreadyManaged(session_id, torrent) => {
                // what else it downloads is settled once the caller says what the file is for
                let mut files = self.wanted_files(&torrent);
                files.insert(file_index);
                self.download_files(&torrent, &files).await?;
                Ok((session_id, torrent))
            }
            AddTorrentResponse::ListOnly(_) => bail!("the torrent was listed instead of started"),
        }
    }

    async fn download_files(&self, torrent: &Arc<ManagedTorrent>, files: &HashSet<usize>) -> Result<()> {
        if torrent.is_paused() {
            self.session.unpause(torrent).await?;
        }
        if !downloads_exactly(torrent, files) {
            // the choice can't change while it still checks what is on the disk
            torrent.wait_until_initialized().await?;
            self.session.update_only_files(torrent, files).await?;
        }
        Ok(())
    }

    async fn settle_all(&self) {
        for torrent in self.torrents() {
            self.settle(&torrent).await;
        }
    }

    /// has a torrent download what is wanted from it, or pauses it when that is nothing.
    async fn settle(&self, torrent: &Arc<ManagedTorrent>) {
        let files = self.wanted_files(torrent);
        let is_checking = matches!(torrent.stats().state, TorrentStatsState::Initializing { .. });
        let result = if files.is_empty() {
            if torrent.stats().error.is_some() {
                // only starting over gets it out of that
                return self.remove_from_session(|session_id| session_id == torrent.id()).await;
            }
            if torrent.is_paused() {
                return;
            }
            self.session.pause(torrent).await
        } else if is_checking && !downloads_exactly(torrent, &files) {
            // checking a large file takes a while, and nothing else should wait for that
            return;
        } else {
            self.download_files(torrent, &files).await
        };
        if let Err(e) = result {
            log::warn!("failed to settle torrent {}: {e:#}", torrent.id());
        }
    }

    fn wanted_files(&self, torrent: &ManagedTorrent) -> HashSet<usize> {
        self.demand.lock().unwrap().files(torrent.id(), &torrent.info_hash().as_string())
    }

    fn torrents(&self) -> Vec<Arc<ManagedTorrent>> {
        self.session.with_torrents(|all| all.map(|(_, torrent)| torrent.clone()).collect())
    }

    /// whether a video comes from this computer.
    pub fn serves(&self, url: &str) -> bool {
        self.server.serves(url)
    }

    /// an address for reading along with a video without disturbing it. torrents only give what they
    /// have already.
    pub fn downloaded_url(&self, url: &str) -> String {
        self.server.downloaded_url(url)
    }

    /// an address for a downloaded file, which plays without the torrent.
    pub fn saved_file_url(&self, path: PathBuf) -> String {
        self.server.saved_file_url(path)
    }

    fn known_metadata(&self, handle_id: usize) -> Result<Arc<TorrentMetadata>> {
        let known = self.known.lock().unwrap();
        Ok(known.get(handle_id).context("unknown torrent")?.metadata.clone())
    }

    fn session_torrent(&self, session_id: usize) -> Result<Arc<ManagedTorrent>> {
        self.session.get(TorrentIdOrHash::Id(session_id)).context("the torrent isn't in the session anymore")
    }
}

fn downloads_exactly(torrent: &ManagedTorrent, files: &HashSet<usize>) -> bool {
    torrent.only_files().is_some_and(|only| only.into_iter().collect::<HashSet<_>>() == *files)
}

/// the info hash of a torrent that isn't added yet, none when only the swarm knows.
fn source_hash(source: &AddTorrent) -> Option<String> {
    match source {
        AddTorrent::TorrentFileBytes(bytes) => Some(torrent_from_bytes(bytes).ok()?.info_hash.as_string()),
        AddTorrent::Url(link) => magnet::hex_info_hash(link),
    }
}
