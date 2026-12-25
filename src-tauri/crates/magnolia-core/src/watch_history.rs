use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

use crate::storage::JsonFile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchHistoryItem {
    pub id: u32,
    pub media_type: String,
    pub title: String,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub release_date: Option<String>,
    pub vote_average: Option<f32>,
    pub watched_at: i64,
    pub current_season: Option<u32>,
    pub current_episode: Option<u32>,
    pub current_timestamp: Option<f64>,
    #[serde(default)]
    pub number_of_seasons: Option<u32>,
    #[serde(default)]
    pub last_season_number: Option<u32>,
    #[serde(default)]
    pub last_season_episode_count: Option<u32>,
}

impl WatchHistoryItem {
    fn is(&self, media_id: u32, media_type: &str) -> bool {
        self.id == media_id && self.media_type == media_type
    }

    /// quick play only knows the stored history item, so an update can lack metadata the old entry has.
    fn fill_gaps_from(&mut self, old: Self) {
        self.poster_path = self.poster_path.take().or(old.poster_path);
        self.backdrop_path = self.backdrop_path.take().or(old.backdrop_path);
        self.release_date = self.release_date.take().or(old.release_date);
        self.vote_average = self.vote_average.or(old.vote_average);
        self.number_of_seasons = self.number_of_seasons.or(old.number_of_seasons);
        self.last_season_number = self.last_season_number.or(old.last_season_number);
        self.last_season_episode_count = self.last_season_episode_count.or(old.last_season_episode_count);
    }

    /// builds a history entry from tmdb details (or a stored history item) and
    /// the position just recorded for it.
    pub fn from_media(
        media_id: u32,
        media_type: &str,
        media: &Value,
        position: Option<(Option<u32>, Option<u32>, f64)>,
        watched_at: i64,
    ) -> Self {
        let text = |key: &str| {
            media
                .get(key)
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let number = |key: &str| media.get(key).and_then(|v| v.as_u64()).map(|n| n as u32);

        let seasons: Vec<&Value> = media
            .get("seasons")
            .and_then(|v| v.as_array())
            .map(|list| {
                list.iter()
                    .filter(|s| s.get("season_number").and_then(|n| n.as_u64()).unwrap_or(0) > 0)
                    .collect()
            })
            .unwrap_or_default();
        let last_season = seasons.last();
        let season_count = (!seasons.is_empty()).then_some(seasons.len() as u32);

        let (current_season, current_episode, timestamp) = position.unwrap_or((None, None, 0.0));

        Self {
            id: media_id,
            media_type: media_type.to_string(),
            title: text("title").or_else(|| text("name")).unwrap_or_else(|| "Unknown".to_string()),
            poster_path: text("poster_path"),
            backdrop_path: text("backdrop_path"),
            release_date: text("release_date").or_else(|| text("first_air_date")),
            vote_average: media
                .get("vote_average")
                .and_then(|v| v.as_f64())
                .filter(|v| *v != 0.0)
                .map(|v| v as f32),
            watched_at,
            current_season: current_season.filter(|s| *s > 0),
            current_episode: current_episode.filter(|e| *e > 0),
            current_timestamp: (timestamp > 0.0).then_some(timestamp),
            number_of_seasons: number("number_of_seasons").or(season_count),
            // a stored history item carries these directly instead of a season list
            last_season_number: last_season
                .and_then(|s| s.get("season_number"))
                .and_then(|n| n.as_u64())
                .map(|n| n as u32)
                .or_else(|| number("last_season_number")),
            last_season_episode_count: last_season
                .and_then(|s| s.get("episode_count"))
                .and_then(|n| n.as_u64())
                .map(|n| n as u32)
                .or_else(|| number("last_season_episode_count")),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedHistory {
    items: Vec<WatchHistoryItem>,
}

const MAX_ITEMS: usize = 20;

pub struct WatchHistoryManager {
    file: JsonFile<SavedHistory>,
}

impl WatchHistoryManager {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::open(data_dir.join("watch_history.json")) }
    }

    /// puts a title first, replacing its older entry.
    pub fn add(&self, mut item: WatchHistoryItem) {
        self.file.update(|saved| {
            if let Some(position) = saved.items.iter().position(|old| old.is(item.id, &item.media_type)) {
                item.fill_gaps_from(saved.items.remove(position));
            }
            saved.items.insert(0, item);
            saved.items.truncate(MAX_ITEMS);
        });
    }

    pub fn get(&self) -> Vec<WatchHistoryItem> {
        self.file.read(|saved| saved.items.clone())
    }

    pub fn remove(&self, media_id: u32, media_type: &str) {
        self.file.update(|saved| saved.items.retain(|item| !item.is(media_id, media_type)));
    }

    pub fn clear(&self) {
        self.file.update(|saved| saved.items.clear());
    }
}
