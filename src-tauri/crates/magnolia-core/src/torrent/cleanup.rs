//! frees the disk space of torrents that aren't watched anymore.

use anyhow::Result;
use librqbit::api::TorrentIdOrHash;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::cancellation::SessionFile;
use super::TorrentManager;

/// what becomes of the warmed up torrent when everything else is deleted.
enum WarmTorrent {
    /// it holds nothing but the file about to play, so it keeps its peers. its folder stays whole,
    /// since what a torrent downloads into a deleted file is lost
    Keep { session_id: usize, folder: PathBuf },
    /// it still holds other files, which only starting over lets go of
    Restart { magnet_link: String, file_index: usize },
}

impl TorrentManager {
    /// clears the download folder before something new plays, except for what is downloaded to be
    /// kept. an open file keeps its disk space even after it is deleted, so its torrent has to
    /// leave the session first.
    pub async fn wipe_downloads(self: &Arc<Self>) -> Result<()> {
        self.demand.lock().unwrap().playing = None;
        let warm = self.warm_torrent();
        let mut kept_ids = self.downloading_ids();
        let mut kept_paths = self.unfinished_folders();
        if let Some(WarmTorrent::Keep { session_id, folder }) = &warm {
            kept_ids.push(*session_id);
            kept_paths.push(folder.clone());
        }

        self.remove_from_session(|session_id| !kept_ids.contains(&session_id)).await;
        self.settle_all().await;
        let download_dir = self.download_dir.clone();
        tokio::task::spawn_blocking(move || remove_all_except(&download_dir, &kept_paths)).await?;

        if let Some(WarmTorrent::Restart { magnet_link, file_index }) = warm {
            if let Err(e) = self.warm(&magnet_link, file_index).await {
                log::warn!("failed to restart the warm torrent: {e:#}");
            }
        }
        Ok(())
    }

    /// stops everything and deletes what was only streamed, when the app closes.
    pub async fn shut_down(&self) {
        self.remove_from_session(|_| true).await;
        remove_all_except(&self.download_dir, &self.unfinished_folders());
    }

    fn unfinished_folders(&self) -> Vec<PathBuf> {
        self.demand.lock().unwrap().unfinished.iter().map(|info_hash| self.download_dir.join(info_hash)).collect()
    }

    fn downloading_ids(&self) -> Vec<usize> {
        let torrents = self.torrents();
        let demand = self.demand.lock().unwrap();
        let is_downloading = |hash: String| demand.downloads.contains_key(&hash);
        torrents.iter().filter(|torrent| is_downloading(torrent.info_hash().as_string())).map(|torrent| torrent.id()).collect()
    }

    fn warm_torrent(&self) -> Option<WarmTorrent> {
        let SessionFile { session_id, file_index } = self.demand.lock().unwrap().warm.as_ref()?.file;
        let torrent = self.session_torrent(session_id).ok()?;

        let progress = torrent.stats().file_progress;
        let holds_other_files = progress.iter().enumerate().any(|(index, bytes)| index != file_index && *bytes > 0);
        // a torrent with downloads can't start over, so what else it holds goes once they are done
        if holds_other_files && !self.downloading_ids().contains(&session_id) {
            let known = self.known.lock().unwrap();
            let is_warm = |stream: &super::PreparedStream| stream.session_id == session_id;
            let magnet_link = known.iter().find(|torrent| torrent.stream.as_ref().is_some_and(is_warm))?;
            return Some(WarmTorrent::Restart { magnet_link: magnet_link.magnet_link.clone(), file_index });
        }
        Some(WarmTorrent::Keep { session_id, folder: torrent.output_folder().to_path_buf() })
    }

    pub(super) async fn remove_from_session(&self, should_remove: impl Fn(usize) -> bool) {
        let removed: Vec<usize> =
            self.session.with_torrents(|all| all.map(|(id, _)| id).filter(|id| should_remove(*id)).collect());
        for session_id in &removed {
            if let Err(e) = self.session.delete(TorrentIdOrHash::Id(*session_id), false).await {
                log::warn!("failed to remove torrent {session_id}: {e:#}");
            }
        }

        for torrent in self.known.lock().unwrap().iter_mut() {
            torrent.stream.take_if(|stream| removed.contains(&stream.session_id));
        }
        self.resume_hints.cancel_where(|file| removed.contains(&file.session_id));
        self.demand.lock().unwrap().forget(&removed);
    }
}

/// empties a folder, except for some files and folders and the way to them.
fn remove_all_except(dir: &Path, keep: &[PathBuf]) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if keep.contains(&path) {
            continue;
        }
        // a link is removed itself, never what it points to
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_dir && keep.iter().any(|keep| keep.starts_with(&path)) {
            remove_all_except(&path, keep);
            continue;
        }
        let result = if is_dir { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        if let Err(e) = result {
            log::warn!("failed to delete {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_kept_files_and_folders_survive() {
        let dir = tempfile::tempdir().unwrap();
        let file = |path: &str| {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "video").unwrap();
            path
        };
        let kept = [file("pack/season/02.mkv"), dir.path().join("downloading")];
        let downloading = file("downloading/season/01.mkv");
        let others = [file("pack/season/01.mkv"), file("pack/extras/a.mkv"), file("movie.mkv")];

        remove_all_except(dir.path(), &kept);
        assert!(kept[0].exists() && downloading.exists());
        assert!(others.iter().all(|path| !path.exists()));

        remove_all_except(dir.path(), &[]);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
