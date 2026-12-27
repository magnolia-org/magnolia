use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

use crate::storage::JsonFile;
use crate::watch_state::{episode_key, progress_key, with_watched_flag, ProgressEntry};

/// a position reported by the player.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressUpdate {
    pub media_id: u32,
    pub media_type: String,
    #[serde(default)]
    pub season: Option<u32>,
    #[serde(default)]
    pub episode: Option<u32>,
    pub position: f64,
    pub duration: f64,
    /// set once the player decided this file is done, e.g. the credits were reached
    #[serde(default)]
    pub completed: bool,
    /// tmdb details (or a stored history item) to add the title to watch history with
    #[serde(default)]
    pub media: Option<Value>,
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedProgress {
    /// by `progress_key` for titles and `episode_key` for episodes
    progress: HashMap<String, Value>,
}

pub struct WatchProgressManager {
    file: JsonFile<SavedProgress>,
}

impl WatchProgressManager {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::open(data_dir.join("watch_progress.json")) }
    }

    pub fn get_all(&self) -> HashMap<String, Value> {
        self.file.read(|saved| saved.progress.clone())
    }

    /// every entry with its `watched` flag filled in.
    pub fn get_all_with_watched(&self) -> HashMap<String, Value> {
        self.file.read(|saved| {
            saved.progress.iter().map(|(key, entry)| (key.clone(), with_watched_flag(entry))).collect()
        })
    }

    pub fn get_entry(&self, media_id: u32, media_type: &str) -> Option<ProgressEntry> {
        self.file.read(|saved| ProgressEntry::from_value(saved.progress.get(&progress_key(media_id, media_type))?))
    }

    /// by the `episode_key` of an episode or the `progress_key` of a movie.
    pub fn is_watched(&self, key: &str) -> bool {
        self.file
            .read(|saved| ProgressEntry::from_value(saved.progress.get(key)?))
            .is_some_and(|entry| entry.is_watched())
    }

    /// saves a player position under the title key and, for episodes, the episode
    /// key too. returns none when the player has no usable position yet.
    pub fn record(&self, update: &ProgressUpdate) -> Option<ProgressEntry> {
        let has_position = update.position > 0.0 && update.duration > 0.0;
        if update.media_id == 0 || !has_position {
            return None;
        }

        let episode = update.season.zip(update.episode);
        let now = now_millis();
        let mut entry = ProgressEntry {
            current_timestamp: Some(update.position.floor()),
            duration: Some(update.duration.floor()),
            current_season: episode.map(|(season, _)| season),
            current_episode: episode.map(|(_, episode)| episode),
            completed: update.completed.then_some(true),
            updated_at: Some(now),
            completed_at: None,
        };

        let title_key = progress_key(update.media_id, &update.media_type);
        let episode_key = episode
            .filter(|(season, episode)| *season > 0 && *episode > 0)
            .map(|(season, episode)| episode_key(update.media_id, &update.media_type, season, episode));

        self.file.update(|saved| {
            // keep the first finish time so saves during the credits don't reorder history
            if entry.is_watched() {
                let first_finish = saved
                    .progress
                    .get(episode_key.as_ref().unwrap_or(&title_key))
                    .and_then(ProgressEntry::from_value)
                    .filter(ProgressEntry::is_watched)
                    .and_then(|previous| previous.completed_at)
                    .filter(|time| *time > 0);
                entry.completed_at = Some(first_finish.unwrap_or(now));
            }

            let value = serde_json::to_value(&entry).ok()?;
            if let Some(key) = episode_key {
                saved.progress.insert(key, value.clone());
            }
            saved.progress.insert(title_key, value);
            Some(entry)
        })
    }

    /// copies an episode's saved state to other episodes, for tmdb episodes that share a file.
    pub fn mirror_episode(&self, media_id: u32, media_type: &str, from: (u32, u32), to: &[(u32, u32)]) {
        self.file.update(|saved| {
            let source = episode_key(media_id, media_type, from.0, from.1);
            let Some(value) = saved.progress.get(&source).cloned() else { return };
            for (season, episode) in to.iter().filter(|slot| **slot != from) {
                saved.progress.insert(episode_key(media_id, media_type, *season, *episode), value.clone());
            }
        });
    }

    pub fn set_all(&self, progress: HashMap<String, Value>) {
        self.file.update(|saved| saved.progress = progress);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(position: f64, completed: bool) -> ProgressUpdate {
        ProgressUpdate {
            media_id: 42,
            media_type: "tv".to_string(),
            season: Some(1),
            episode: Some(3),
            position,
            duration: 1400.0,
            completed,
            media: None,
        }
    }

    #[test]
    fn records_title_and_episode_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let manager = WatchProgressManager::new(tmp.path());

        assert!(manager.record(&update(0.0, false)).is_none());

        let entry = manager.record(&update(300.4, false)).unwrap();
        assert_eq!(entry.current_timestamp, Some(300.0));
        assert!(entry.completed_at.is_none());

        let all = manager.get_all_with_watched();
        assert_eq!(all["42-tv"]["currentEpisode"], 3);
        assert_eq!(all["42-tv-S1-E3"]["watched"], false);

        // the first finish time sticks while the credits keep saving
        let first = manager.record(&update(1300.0, true)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let later = manager.record(&update(1350.0, true)).unwrap();
        assert_eq!(first.completed_at, later.completed_at);
        assert_eq!(manager.get_all_with_watched()["42-tv"]["watched"], true);

        // persisted to disk
        let reloaded = WatchProgressManager::new(tmp.path());
        assert_eq!(reloaded.get_entry(42, "tv").unwrap().current_timestamp, Some(1350.0));
    }
}
