//! what a search is asked for, and what it reports back.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{EpisodeId, PassKind, SearchResult};
use crate::anime::AnimeEpisode;

/// a torrent search for one movie or episode.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentSearchRequest {
    #[serde(default)]
    pub tmdb_id: Option<u32>,
    /// "movie" or "tv"
    pub media_type: String,
    pub title: String,
    /// what the user typed instead of the title, if anything
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub genre_ids: Vec<u32>,
    #[serde(default)]
    pub release_year: Option<u32>,
    #[serde(default)]
    pub season: Option<u32>,
    #[serde(default)]
    pub episode: Option<u32>,
    /// for trackers that look shows up by imdb id
    #[serde(default)]
    pub imdb_id: Option<String>,
    /// tracker extension ids, empty for auto, none for the saved preference
    #[serde(default)]
    pub trackers: Option<Vec<String>>,
    /// tmdb's original_language, which tells japanese anime from western cartoons
    #[serde(default)]
    pub original_language: Option<String>,
    /// episode counts of the show's regular seasons, for anime numbering
    #[serde(default)]
    pub season_episode_counts: HashMap<u32, u32>,
    /// "yyyy-mm-dd", for anime numbering
    #[serde(default)]
    pub episode_air_date: Option<String>,
    /// every episode that is to be downloaded, empty when one is to be played
    #[serde(default)]
    pub wanted: Vec<EpisodeId>,
}

/// one tracker running one query.
#[derive(Debug, Clone, Serialize)]
pub struct SearchJob {
    pub tracker_id: String,
    pub tracker: String,
    pub kind: PassKind,
    pub query: String,
}

/// progress of a streaming search, in the order it happens.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SearchEvent {
    Started {
        search_id: u64,
        query: String,
        /// "anime", "movie" or "tv", which decides the trackers used in auto mode
        media_type: String,
        /// where the episode falls in anilist's numbering, for anime
        anime: Option<AnimeEpisode>,
        jobs: Vec<SearchJob>,
    },
    /// more jobs, when the first ones found too little
    JobsAdded {
        search_id: u64,
        reason: String,
        jobs: Vec<SearchJob>,
    },
    /// new results, or known ones (same `key`) another tracker added to
    Results {
        search_id: u64,
        results: Vec<SearchResult>,
    },
    JobFinished {
        search_id: u64,
        job: SearchJob,
        count: usize,
        error: Option<String>,
        elapsed_ms: u64,
        cached: bool,
    },
    Finished {
        search_id: u64,
        total: usize,
        elapsed_ms: u64,
        cancelled: bool,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct TorrentSearchResponse {
    pub search_id: u64,
    pub query: String,
    pub media_type: String,
    pub anime: Option<AnimeEpisode>,
    /// best first
    pub results: Vec<SearchResult>,
}
