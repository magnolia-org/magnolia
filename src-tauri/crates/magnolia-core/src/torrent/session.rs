//! the librqbit session every torrent lives in.

use anyhow::{Context, Result};
use librqbit::dht::PersistentDht;
use librqbit::storage::filesystem::FilesystemStorageFactory;
use librqbit::storage::middleware::write_through_cache::WriteThroughCacheStorageFactory;
use librqbit::storage::StorageFactoryExt;
use librqbit::{ConnectionOptions, ListenerMode, ListenerOptions, PeerConnectionOptions, Session, SessionOptions};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// added to every torrent. magnets from search results often have few trackers or none, which
/// leaves finding peers to the dht alone, the slowest way to the first one.
const EXTRA_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://explodie.org:6969/announce",
    "udp://opentracker.io:6969/announce",
    "udp://tracker.theoks.net:6969/announce",
];

/// dead peers are common, so giving up on them early finds live ones sooner.
const PEER_CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const PEER_READ_WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// every open stream holds one of these, and so do disk writes.
const WORKER_THREADS: usize = 16;
const WRITE_CACHE_BYTES: u64 = 128 * 1024 * 1024;

/// starts an empty session. torrents of earlier runs aren't restored, which would hold up the
/// launch for something nobody asked to play.
pub(super) async fn start(download_dir: &Path) -> Result<Arc<Session>> {
    match Session::new_with_opts(download_dir.to_path_buf(), options()).await {
        Ok(session) => Ok(session),
        Err(e) => {
            log::warn!("failed to start the torrent session, trying again without the saved dht: {e:#}");
            forget_dht();
            Session::new_with_opts(download_dir.to_path_buf(), options())
                .await
                .context("failed to start the torrent session")
        }
    }
}

fn options() -> SessionOptions {
    SessionOptions {
        connect: Some(ConnectionOptions {
            peer_opts: Some(PeerConnectionOptions {
                connect_timeout: Some(PEER_CONNECT_TIMEOUT),
                read_write_timeout: Some(PEER_READ_WRITE_TIMEOUT),
                ..Default::default()
            }),
            ..Default::default()
        }),
        runtime_worker_threads: Some(WORKER_THREADS),
        // recently written pieces stay in memory, so the player gets them without touching the disk
        default_storage_factory: Some(
            WriteThroughCacheStorageFactory::new(WRITE_CACHE_BYTES, FilesystemStorageFactory::default()).boxed(),
        ),
        trackers: EXTRA_TRACKERS.iter().filter_map(|tracker| url::Url::parse(tracker).ok()).collect(),
        // most of a swarm sits behind nat, so peers have to be able to reach us
        listen: Some(ListenerOptions {
            mode: ListenerMode::TcpAndUtp,
            enable_upnp_port_forwarding: true,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// the dht takes the same port on every run, and fails for good once that port is taken, which
/// windows does by itself for hyper-v and wsl. without its file it picks a new one.
fn forget_dht() {
    let Ok(path) = PersistentDht::default_persistence_filename() else { return };
    if let Err(e) = std::fs::remove_file(&path) {
        log::warn!("failed to remove {}: {e}", path.display());
    }
}
