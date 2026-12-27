//! which torrent file plays each episode. movies are season 0, episode 0.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::storage::JsonFile;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpisodeTorrent {
    pub magnet_link: String,
    pub file_index: usize,
    /// bytes, unknown for files picked before it was saved
    #[serde(default)]
    pub size: Option<u64>,
}

/// the torrent file picked for one episode.
#[derive(Debug, Clone)]
pub struct Selection {
    pub season: u32,
    pub episode: u32,
    pub torrent: EpisodeTorrent,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeasonTorrents {
    pub episodes: HashMap<u32, EpisodeTorrent>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShowTorrents {
    pub seasons: HashMap<u32, SeasonTorrents>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedTorrents {
    /// by tmdb id
    shows: HashMap<u32, ShowTorrents>,
}

pub struct TrackingManager {
    file: JsonFile<SavedTorrents>,
}

impl TrackingManager {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::open(data_dir.join("history.json")) }
    }

    pub fn save(&self, show_id: u32, selections: impl IntoIterator<Item = Selection>) {
        self.file.update(|saved| {
            let show = saved.shows.entry(show_id).or_default();
            for Selection { season, episode, torrent } in selections {
                show.seasons.entry(season).or_default().episodes.insert(episode, torrent);
            }
        });
    }

    pub fn get(&self, show_id: u32, season: u32, episode: u32) -> Option<EpisodeTorrent> {
        self.file
            .read(|saved| saved.shows.get(&show_id)?.seasons.get(&season)?.episodes.get(&episode).cloned())
    }

    pub fn get_show(&self, show_id: u32) -> Option<ShowTorrents> {
        self.file.read(|saved| saved.shows.get(&show_id).cloned())
    }

    pub fn remove(&self, show_id: u32, season: u32, episode: u32) {
        self.file.update(|saved| {
            saved.shows.get_mut(&show_id)?.seasons.get_mut(&season)?.episodes.remove(&episode)
        });
    }

    /// forgets a torrent for every episode that plays from it.
    pub fn remove_torrent(&self, show_id: u32, magnet_link: &str) {
        self.file.update(|saved| {
            let seasons = saved.shows.get_mut(&show_id).into_iter().flat_map(|show| show.seasons.values_mut());
            for season in seasons {
                season.episodes.retain(|_, torrent| torrent.magnet_link != magnet_link);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(episode: u32, magnet_link: &str) -> Selection {
        let torrent = EpisodeTorrent { magnet_link: magnet_link.to_string(), file_index: episode as usize, size: None };
        Selection { season: 1, episode, torrent }
    }

    #[test]
    fn a_removed_torrent_leaves_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let tracking = TrackingManager::new(dir.path());
        tracking.save(7, [selection(1, "pack"), selection(2, "pack"), selection(3, "single")]);
        tracking.remove_torrent(7, "pack");

        assert_eq!(tracking.get(7, 1, 1), None);
        assert_eq!(tracking.get(7, 1, 3).unwrap().file_index, 3);

        tracking.remove(7, 1, 3);
        assert_eq!(TrackingManager::new(dir.path()).get(7, 1, 3), None);
    }
}
