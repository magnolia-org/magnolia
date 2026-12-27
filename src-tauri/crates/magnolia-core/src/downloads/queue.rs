//! the saved list of downloads, and whose turn it is.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use super::{Download, DownloadState};
use crate::storage::JsonFile;

/// a few at once finish sooner than all together, and the first episodes can be watched earlier.
const MAX_ACTIVE: usize = 3;
/// ones that don't get anywhere make room for others, but only for this many in total.
const MAX_ACTIVE_WITH_STALLED: usize = 10;

#[derive(Default, Serialize, Deserialize)]
struct SavedDownloads {
    downloads: Vec<Download>,
}

/// progress changes every second, so it is only written to the disk along with something else.
pub(super) struct DownloadQueue {
    file: JsonFile<SavedDownloads>,
    downloads: RwLock<Vec<Download>>,
}

impl DownloadQueue {
    pub fn open(path: PathBuf) -> Self {
        let file = JsonFile::<SavedDownloads>::open(path);
        let downloads = RwLock::new(file.read(|saved| saved.downloads.clone()));
        Self { file, downloads }
    }

    pub fn read<R>(&self, read: impl FnOnce(&[Download]) -> R) -> R {
        read(&self.downloads.read().unwrap())
    }

    pub fn save(&self) {
        let downloads = self.read(<[Download]>::to_vec);
        self.file.update(|saved| saved.downloads = downloads);
    }

    /// the user may have deleted files by hand.
    pub fn forget_missing_files(&self, dir: &Path) {
        let is_there = |download: &Download| download.file.as_ref().is_none_or(|file| dir.join(file).is_file());
        if self.read(|all| !all.iter().all(is_there)) {
            self.change(|all| all.retain(is_there));
        }
    }

    /// leaves out what is there already. one that failed or had no source starts over from its new one.
    pub fn add(&self, downloads: Vec<Download>) {
        self.change(|all| {
            for download in downloads {
                match all.iter_mut().find(|other| other.id == download.id) {
                    Some(known) if !known.is_under_way() => *known = download,
                    Some(known) if known.state == DownloadState::Paused => known.state = DownloadState::Queued,
                    Some(_) => {}
                    None => all.push(download),
                }
            }
        });
    }

    pub fn pause(&self, ids: &[String]) {
        self.change_each(ids, |download| {
            if download.state == DownloadState::Queued {
                download.state = DownloadState::Paused;
            }
        });
    }

    pub fn resume(&self, ids: &[String]) {
        self.change_each(ids, |download| {
            if matches!(download.state, DownloadState::Paused | DownloadState::Failed) {
                download.state = DownloadState::Queued;
                download.error = None;
            }
        });
    }

    pub fn set_watched(&self, id: &str, to_delete: bool, next_wanted: bool) {
        self.change_one(id, |download| {
            download.to_delete = to_delete;
            download.next_wanted = next_wanted;
        });
    }

    pub fn keep(&self, ids: &[String]) {
        self.change_each(ids, |download| download.to_delete = false);
    }

    pub fn forget_next(&self, ids: &[String]) {
        self.change_each(ids, |download| download.next_wanted = false);
    }

    pub fn remove(&self, ids: &[String]) -> Vec<Download> {
        self.change(|all| all.extract_if(.., |download| ids.contains(&download.id)).collect())
    }

    pub fn fail(&self, id: &str, error: String) {
        self.change_one(id, |download| {
            download.state = DownloadState::Failed;
            download.error = Some(error);
        });
    }

    pub fn finish(&self, id: &str, file: PathBuf, original_name: Option<String>) {
        self.change_one(id, |download| {
            download.state = DownloadState::Done;
            download.error = None;
            download.downloaded = download.size;
            download.file = Some(file);
            download.original_name = original_name;
        });
    }

    pub fn set_progress(&self, id: &str, downloaded: u64, size: u64) {
        let mut all = self.downloads.write().unwrap();
        if let Some(download) = all.iter_mut().find(|download| download.id == id) {
            download.downloaded = downloaded;
            download.size = size;
        }
    }

    fn change_one(&self, id: &str, change: impl FnOnce(&mut Download)) {
        self.change(|all| all.iter_mut().find(|download| download.id == id).map(change));
    }

    fn change_each(&self, ids: &[String], change: impl Fn(&mut Download)) {
        self.change(|all| all.iter_mut().filter(|download| ids.contains(&download.id)).for_each(change));
    }

    fn change<R>(&self, change: impl FnOnce(&mut Vec<Download>) -> R) -> R {
        let result = change(&mut self.downloads.write().unwrap());
        self.save();
        result
    }
}

/// the downloads whose turn it is, first come first served.
pub(super) fn pick_active(downloads: &[Download], stalled: &HashSet<String>) -> HashSet<String> {
    let mut active = HashSet::new();
    let mut moving = 0;
    for download in downloads.iter().filter(|download| download.state == DownloadState::Queued) {
        if moving == MAX_ACTIVE || active.len() == MAX_ACTIVE_WITH_STALLED {
            break;
        }
        if !stalled.contains(&download.id) {
            moving += 1;
        }
        active.insert(download.id.clone());
    }
    active
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::Value;

    pub fn episode(number: u32) -> Download {
        Download {
            id: format!("9-tv-S1-E{number}"),
            media_id: 9,
            media_type: "tv".to_string(),
            season: 1,
            episode: number,
            media: Value::Null,
            episode_name: None,
            magnet_link: String::new(),
            file_index: number as usize,
            client: None,
            state: DownloadState::Queued,
            error: None,
            size: 100,
            downloaded: 0,
            file: None,
            original_name: None,
            to_delete: false,
            next_wanted: false,
        }
    }

    fn ids(numbers: &[u32]) -> Vec<String> {
        numbers.iter().map(|number| episode(*number).id).collect()
    }

    fn queue(dir: &Path, numbers: std::ops::RangeInclusive<u32>) -> DownloadQueue {
        let queue = DownloadQueue::open(dir.join("downloads.json"));
        queue.add(numbers.map(episode).collect());
        queue
    }

    #[test]
    fn the_first_ones_go_first_and_stalled_ones_make_room() {
        let dir = tempfile::tempdir().unwrap();
        let queue = queue(dir.path(), 1..=20);
        let active = |stalled: &[u32]| {
            let stalled = ids(stalled).into_iter().collect();
            queue.read(|all| pick_active(all, &stalled))
        };
        assert_eq!(active(&[]), HashSet::from_iter(ids(&[1, 2, 3])));
        assert_eq!(active(&[2]), HashSet::from_iter(ids(&[1, 2, 3, 4])));
        assert_eq!(active(&(1..=20).collect::<Vec<_>>()).len(), MAX_ACTIVE_WITH_STALLED);

        queue.pause(&ids(&[1]));
        queue.finish(&ids(&[2])[0], PathBuf::from("2.mkv"), None);
        assert_eq!(active(&[]), HashSet::from_iter(ids(&[3, 4, 5])));
    }

    #[test]
    fn downloads_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let before = queue(dir.path(), 1..=3);
        before.set_progress(&ids(&[1])[0], 40, 200);
        before.finish(&ids(&[2])[0], PathBuf::from("2.mkv"), None);
        before.fail(&ids(&[3])[0], "no space left".to_string());

        let after = DownloadQueue::open(dir.path().join("downloads.json"));
        after.read(|all| {
            assert_eq!((all[0].downloaded, all[0].size), (40, 200));
            assert_eq!((all[1].state, all[1].downloaded), (DownloadState::Done, 100));
            assert_eq!(all[2].error.as_deref(), Some("no space left"));
        });

        // the finished file isn't there
        after.forget_missing_files(dir.path());
        assert_eq!(after.read(<[Download]>::len), 2);
    }

    #[test]
    fn adding_again_only_revives_what_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let queue = queue(dir.path(), 1..=3);
        queue.set_progress(&ids(&[1])[0], 40, 200);
        queue.pause(&ids(&[1]));
        queue.fail(&ids(&[2])[0], "gone".to_string());

        let other_source = Download { file_index: 77, ..episode(2) };
        queue.add(vec![episode(1), other_source, episode(3)]);
        queue.read(|all| {
            assert_eq!(all.len(), 3);
            assert_eq!((all[0].state, all[0].downloaded), (DownloadState::Queued, 40));
            assert_eq!((all[1].state, all[1].file_index), (DownloadState::Queued, 77));
        });
    }
}
