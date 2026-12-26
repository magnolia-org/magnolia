use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::storage::JsonFile;

/// the audio and subtitles picked for a torrent. ids are mpv's track ids.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackPreference {
    pub audio_track_id: Option<i64>,
    /// matched when the track id isn't saved or doesn't fit
    pub audio_language: Option<String>,
    /// none without subtitles, or with ones from outside the file
    pub subtitle_track_id: Option<i64>,
    /// finds subtitles from outside the file again
    pub subtitle_language: Option<String>,
    /// seconds, positive to show subtitles later
    pub subtitle_offset: Option<f64>,
    /// whether the offset comes on top of an automatic sync
    pub subtitle_synced: bool,
}

/// which of the subtitles found online was picked for a show, to pick its like in other episodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubtitlePick {
    pub language: String,
    /// the name of the site
    pub source: String,
    /// "SDH" or "Forced"
    pub kind: Option<String>,
    /// how many like it were listed above it
    pub position: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedPreferences {
    /// by magnet link
    torrents: HashMap<String, TrackPreference>,
    /// by tmdb id
    shows: HashMap<i64, SubtitlePick>,
}

pub struct TrackPreferencesManager {
    file: JsonFile<SavedPreferences>,
}

impl TrackPreferencesManager {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::open(data_dir.join("track_preferences.json")) }
    }

    pub fn save(&self, magnet_link: String, preference: TrackPreference) {
        self.file.update(|saved| saved.torrents.insert(magnet_link, preference));
    }

    pub fn get(&self, magnet_link: &str) -> Option<TrackPreference> {
        self.file.read(|saved| saved.torrents.get(magnet_link).cloned())
    }

    /// none forgets the last one.
    pub fn save_pick(&self, show_id: i64, pick: Option<SubtitlePick>) {
        self.file.update(|saved| match pick {
            Some(pick) => saved.shows.insert(show_id, pick),
            None => saved.shows.remove(&show_id),
        });
    }

    pub fn pick(&self, show_id: i64) -> Option<SubtitlePick> {
        self.file.read(|saved| saved.shows.get(&show_id).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_are_added_to_older_files() {
        let dir = tempfile::tempdir().unwrap();
        let older = r#"{"torrents": {"magnet:a": {"subtitle_language": "en"}}}"#;
        std::fs::write(dir.path().join("track_preferences.json"), older).unwrap();
        let pick = SubtitlePick { language: "en".into(), source: "Gestdown".into(), kind: None, position: 1 };
        TrackPreferencesManager::new(dir.path()).save_pick(7, Some(pick.clone()));

        let preferences = TrackPreferencesManager::new(dir.path());
        assert_eq!(preferences.pick(7), Some(pick));
        assert_eq!(preferences.get("magnet:a").unwrap().subtitle_language.as_deref(), Some("en"));
        preferences.save_pick(7, None);
        assert_eq!(preferences.pick(7), None);
    }
}
