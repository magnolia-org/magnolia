//! what a torrent holds. asking the swarm for it can take a minute, so it is asked for once and
//! kept on disk.

use anyhow::{ensure, Context, Result};
use bytes::Bytes;
use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse, Session};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::files::{is_video_file, MediaFile};
use crate::net::{self, MEGABYTE};
use crate::search::{magnet, SearchResult};
use crate::storage::write_atomically;

/// a dead magnet would otherwise be waited on forever.
pub(super) const METADATA_TIMEOUT: Duration = Duration::from_secs(90);
const TORRENT_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_TORRENT_FILE_BYTES: usize = 32 * MEGABYTE;

pub(super) struct TorrentMetadata {
    /// the .torrent file
    pub bytes: Bytes,
    /// peers met while asking the swarm, who can be connected to right away
    pub seen_peers: Vec<SocketAddr>,
    pub video_files: Vec<MediaFile>,
}

pub(super) struct MetadataStore {
    /// .torrent files by info hash
    dir: PathBuf,
    /// where search results said a .torrent file can be downloaded, by info hash
    download_links: Mutex<HashMap<String, String>>,
}

impl MetadataStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, download_links: Mutex::new(HashMap::new()) }
    }

    pub fn remember_download_links(&self, results: &[SearchResult]) {
        let mut links = self.download_links.lock().unwrap();
        for result in results {
            if let (Some(hash), Some(url)) = (magnet::hex_info_hash(&result.magnet_link), &result.torrent_url) {
                links.insert(hash, url.clone());
            }
        }
    }

    /// saves a .torrent file the user picked and returns a magnet for it, which then needs no peers
    /// to list its files.
    pub fn import(&self, path: &Path) -> Result<String> {
        let bytes = net::read_limited(std::fs::File::open(path)?, MAX_TORRENT_FILE_BYTES)?;
        let torrent = librqbit::torrent_from_bytes(&bytes).context("not a valid .torrent file")?;
        let hash = torrent.info_hash.as_string();
        self.save(&hash, &bytes)?;

        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let mut magnet = format!("magnet:?xt=urn:btih:{hash}&dn={}", urlencoding::encode(&name));
        for tracker in torrent.iter_announce() {
            magnet.push_str("&tr=");
            magnet.push_str(&urlencoding::encode_binary(tracker.as_ref()));
        }
        Ok(magnet)
    }

    /// finds out what a torrent holds, from the disk, the tracker's .torrent file or the swarm,
    /// whichever has it first.
    pub async fn resolve(&self, session: &Arc<Session>, link: &str) -> Result<TorrentMetadata> {
        let hash = magnet::hex_info_hash(link);
        let saved = hash.as_deref().and_then(|hash| self.saved(hash));
        let is_saved = saved.is_some();
        let downloaded = match &hash {
            Some(hash) if !is_saved => self.download(hash).await,
            _ => None,
        };
        let source = match saved.or(downloaded) {
            Some(bytes) => AddTorrent::from_bytes(bytes),
            None => from_link(link)?,
        };

        let options = AddTorrentOptions { list_only: true, ..Default::default() };
        let answer = tokio::time::timeout(METADATA_TIMEOUT, session.add_torrent(source, Some(options)))
            .await
            .context("timed out while looking for what the torrent holds")??;
        let AddTorrentResponse::ListOnly(listed) = answer else {
            anyhow::bail!("the torrent was started instead of listed");
        };

        if let Some(hash) = hash.filter(|_| !is_saved) {
            if let Err(e) = self.save(&hash, &listed.torrent_bytes) {
                log::warn!("failed to save the metadata of torrent {hash}: {e:#}");
            }
        }
        let video_files = listed
            .info
            .iter_file_details()
            .enumerate()
            .map(|(index, file)| (index, file.filename.to_string(), file.len))
            .filter(|(_, path, _)| is_video_file(path))
            .map(|(index, path, size)| MediaFile { index, name: file_name(&path), size, path })
            .collect();
        Ok(TorrentMetadata { bytes: listed.torrent_bytes, seen_peers: listed.seen_peers, video_files })
    }

    /// how to start a torrent that may not have been resolved yet.
    pub fn source(&self, link: &str) -> Result<AddTorrent<'static>> {
        match magnet::hex_info_hash(link).and_then(|hash| self.saved(&hash)) {
            Some(bytes) => Ok(AddTorrent::from_bytes(bytes)),
            None => from_link(link),
        }
    }

    fn path(&self, hash: &str) -> PathBuf {
        self.dir.join(format!("{hash}.torrent"))
    }

    fn saved(&self, hash: &str) -> Option<Bytes> {
        let bytes = std::fs::read(self.path(hash)).ok()?;
        verify(&bytes, hash).ok()?;
        Some(bytes.into())
    }

    fn save(&self, hash: &str, bytes: &[u8]) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        Ok(write_atomically(&self.path(hash), bytes)?)
    }

    async fn download(&self, hash: &str) -> Option<Bytes> {
        let url = self.download_links.lock().unwrap().get(hash).cloned()?;
        let download = tokio::time::timeout(TORRENT_DOWNLOAD_TIMEOUT, net::download(&url, MAX_TORRENT_FILE_BYTES));
        let result = match download.await {
            Ok(Ok(bytes)) => verify(&bytes, hash).map(|()| bytes),
            Ok(Err(e)) => Err(anyhow::anyhow!(e)),
            Err(_) => Err(anyhow::anyhow!("timed out")),
        };
        result
            .inspect_err(|e| log::warn!("no .torrent file from the tracker, asking the swarm instead: {e:#}"))
            .ok()
            .map(Bytes::from)
    }
}

fn verify(torrent_file: &[u8], hash: &str) -> Result<()> {
    let actual = librqbit::torrent_from_bytes(torrent_file)?.info_hash.as_string();
    ensure!(actual == hash, "it belongs to another torrent ({actual})");
    Ok(())
}

fn from_link(link: &str) -> Result<AddTorrent<'static>> {
    ensure!(link.starts_with("magnet:") || net::is_web_url(link), "not a magnet or web link");
    Ok(AddTorrent::from_url(link.to_string()))
}

fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_files_are_not_torrent_links() {
        assert!(from_link("/etc/passwd").is_err());
        assert!(from_link("file:///etc/passwd").is_err());
        assert!(from_link("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567").is_ok());
        assert!(from_link("https://example.com/a.torrent").is_ok());
    }

    #[test]
    fn broken_saved_metadata_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let store = MetadataStore::new(dir.path().to_path_buf());
        let hash = "0123456789abcdef0123456789abcdef01234567";
        store.save(hash, b"d4:infod").unwrap();
        assert!(store.saved(hash).is_none());
    }
}
