use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::storage::JsonFile;

/// the streaming client that downloads torrents itself, instead of a debrid extension.
pub const BUILTIN_CLIENT: &str = "builtin";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "mpv", "vlc" or "custom"
    pub external_player: String,
    /// the program started when `external_player` is "custom"
    pub external_player_custom_path: String,
    pub remember_preferences: bool,
    pub show_skip_prompts: bool,
    /// start the next episode by itself when one finishes
    pub autoplay_next_episode: bool,
    pub hide_recommendations: bool,
    /// only show and play what is downloaded, and pause downloads
    pub offline_mode: bool,
    /// how large downloads may be: "any", "medium" or "small"
    pub download_size: String,
    /// delete a download once it was watched
    pub delete_watched: bool,
    /// how many episodes to download after one that was watched, 0 for none
    pub keep_next_episodes: u32,
    pub check_for_updates: bool,
    pub hide_chapter_markers: bool,
    /// empty for none
    pub subtitle_language: String,
    /// move subtitles from outside the video to where people speak
    pub sync_subtitles: bool,
    /// downmix every audio track instead of using the layout the output device asks for
    pub force_stereo_audio: bool,
    /// "fast", "balanced" or "quality"
    pub video_scaling: String,
    /// `BUILTIN_CLIENT` or the id of a debrid extension
    pub streaming_client: String,
    /// tracker extension ids to search, empty for auto
    pub tracker_preference: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            external_player: "vlc".to_string(),
            external_player_custom_path: String::new(),
            remember_preferences: true,
            show_skip_prompts: true,
            autoplay_next_episode: true,
            hide_recommendations: false,
            offline_mode: false,
            download_size: "any".to_string(),
            delete_watched: false,
            keep_next_episodes: 0,
            check_for_updates: true,
            hide_chapter_markers: false,
            subtitle_language: String::new(),
            sync_subtitles: true,
            force_stereo_audio: false,
            video_scaling: "balanced".to_string(),
            streaming_client: BUILTIN_CLIENT.to_string(),
            tracker_preference: Vec::new(),
        }
    }
}

pub struct SettingsManager {
    file: JsonFile<Settings>,
}

impl SettingsManager {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::open(data_dir.join("settings.json")) }
    }

    pub fn get(&self) -> Settings {
        self.file.read(Clone::clone)
    }

    pub fn save(&self, settings: Settings) {
        self.file.update(|saved| *saved = settings);
    }

    pub fn set_tracker_preference(&self, trackers: Vec<String>) {
        self.file.update(|saved| saved.tracker_preference = trackers);
    }
}
