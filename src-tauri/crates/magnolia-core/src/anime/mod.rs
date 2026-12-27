//! anime numbering. tmdb often folds several cours into one season or numbers a show straight
//! through, while fansubs name each anilist entry ("2nd season") and count its episodes from one,
//! or count the whole run.

mod anilist;
pub(crate) mod layout;
mod list;
pub(crate) mod numbering;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::dates::{now, DAY};
use crate::storage::JsonFile;
use crate::Core;
use anilist::{fetch_entries, AnimeEntry};
pub use layout::ShowLayout;
pub use list::AnimeList;
use numbering::{map_episode, number_show};
pub use numbering::{AnimeEpisode, MappedEpisode, ShowNumbering, SplitSeasons, TmdbEpisode, TmdbEpisodeDate};

/// shows still airing get new episodes and dates, finished ones don't.
const AIRING_TTL: i64 = DAY;
const FINISHED_TTL: i64 = 30 * DAY;

#[derive(Serialize, Deserialize)]
struct CachedShow {
    fetched: i64,
    entries: Vec<AnimeEntry>,
}

impl CachedShow {
    fn is_fresh(&self) -> bool {
        let ttl = if self.entries.iter().any(|entry| entry.airing) { AIRING_TTL } else { FINISHED_TTL };
        now() - self.fetched < ttl
    }
}

/// what anilist said about each show, and the numbering worked out from it, by tmdb id.
pub struct AnimeDb {
    shows: JsonFile<HashMap<u32, CachedShow>>,
    numbering: JsonFile<HashMap<u32, ShowNumbering>>,
}

impl AnimeDb {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            shows: JsonFile::open(data_dir.join("anime_db.json")),
            numbering: JsonFile::open(data_dir.join("anime_numbering.json")),
        }
    }

    /// the numbering last worked out for a show.
    pub fn numbering(&self, tmdb_id: u32) -> Option<ShowNumbering> {
        self.numbering.read(|all| all.get(&tmdb_id).cloned())
    }

    fn save_numbering(&self, tmdb_id: u32, numbering: &ShowNumbering) {
        if self.numbering.read(|all| all.get(&tmdb_id) != Some(numbering)) {
            self.numbering.update(|all| all.insert(tmdb_id, numbering.clone()));
        }
    }

    fn entries(&self, tmdb_id: u32, is_usable: impl Fn(&CachedShow) -> bool) -> Option<Vec<AnimeEntry>> {
        self.shows.read(|shows| shows.get(&tmdb_id).filter(|show| is_usable(show)).map(|show| show.entries.clone()))
    }

    fn save_entries(&self, tmdb_id: u32, entries: Vec<AnimeEntry>) {
        self.shows.update(|shows| shows.insert(tmdb_id, CachedShow { fetched: now(), entries }));
    }
}

impl Core {
    /// a show's anilist entries, or none when it isn't in the anime list or anilist can't
    /// be reached (an older copy is used then).
    async fn anime_entries(&self, tmdb_id: u32) -> Option<Vec<AnimeEntry>> {
        if let Some(entries) = self.anime_db.entries(tmdb_id, CachedShow::is_fresh) {
            return Some(entries);
        }
        let ids = self.anime_list.anilist_ids(tmdb_id);
        if ids.is_empty() {
            return None;
        }
        match fetch_entries(&ids).await {
            Ok(entries) => {
                self.anime_db.save_entries(tmdb_id, entries.clone());
                Some(entries)
            }
            Err(e) => {
                log::warn!("anime numbering for tmdb {}: {}", tmdb_id, e);
                self.anime_db.entries(tmdb_id, |_| true)
            }
        }
    }

    /// where a tmdb episode of an anime falls in anilist's numbering, and the show's layout
    /// to read release names with.
    pub async fn anime_episode(&self, tmdb_id: u32, tmdb: &TmdbEpisode) -> Option<(AnimeEpisode, ShowLayout)> {
        let entries = self.anime_entries(tmdb_id).await?;
        // the show's saved numbering has seen every episode, so it knows what one alone can't
        let saved = self.anime_db.numbering(tmdb_id);
        let mut counts = saved.as_ref().map(|n| n.season_counts()).unwrap_or_default();
        counts.extend(tmdb.season_episode_counts.iter().filter(|(s, _)| **s >= 1));
        let split_seasons = saved.as_ref().map(|n| n.split_seasons()).unwrap_or_default();
        let episode = saved
            .and_then(|n| n.get(tmdb.season, tmdb.episode).cloned())
            .map(|m| m.anime)
            .or_else(|| map_episode(&entries, tmdb))?;
        Some((episode, ShowLayout::new(&entries, counts).with_split_seasons(split_seasons)))
    }

    /// the layout of an anime whose numbering was saved, for picking files out of a pack.
    pub async fn anime_layout(&self, tmdb_id: u32, numbering: &ShowNumbering) -> Option<ShowLayout> {
        let entries = self.anime_entries(tmdb_id).await?;
        Some(ShowLayout::new(&entries, numbering.season_counts()).with_split_seasons(numbering.split_seasons()))
    }

    /// the tmdb episodes that air as one with this one (split anime episodes share a file
    /// and a watch state), first to last. just the episode itself otherwise.
    pub fn episode_group(&self, media_id: u32, media_type: &str, season: u32, episode: u32) -> Vec<(u32, u32)> {
        match self.anime_db.numbering(media_id).filter(|_| media_type == "tv") {
            Some(numbering) => numbering.group(season, episode),
            None => vec![(season, episode)],
        }
    }

    /// every set of tmdb episodes of a show that air as one, from its saved numbering. empty
    /// for shows that aren't anime or were never numbered.
    pub fn episode_groups(&self, media_id: u32) -> Vec<Vec<(u32, u32)>> {
        self.anime_db.numbering(media_id).map(|n| n.split_groups()).unwrap_or_default()
    }

    /// anilist numbering for every episode of an anime, saved so file picking and watch
    /// tracking can treat split episodes as one.
    pub async fn anime_numbering(&self, tmdb_id: u32, episodes: &[TmdbEpisodeDate]) -> Option<ShowNumbering> {
        let numbering = number_show(&self.anime_entries(tmdb_id).await?, episodes);
        if numbering.episodes.is_empty() {
            return None;
        }
        self.anime_db.save_numbering(tmdb_id, &numbering);
        Some(numbering)
    }
}
