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

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedPreferences {
    /// by magnet link
    torrents: HashMap<String, TrackPreference>,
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
}
