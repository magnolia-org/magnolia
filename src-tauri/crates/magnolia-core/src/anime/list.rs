use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::dates::{now, DAY};
use crate::net::{self, MEGABYTE};
use crate::storage::JsonFile;

const LIST_URL: &str =
    "https://raw.githubusercontent.com/Fribb/anime-lists/refs/heads/master/anime-list-full.json";
const MAX_LIST_BYTES: usize = 128 * MEGABYTE;
/// what older versions saved the list as.
const OLD_FILES: &[&str] = &["anime_tv_ids.json", "anime_tv_ids_meta.json", "anime_tv_anilist.json"];

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedList {
    /// unix seconds
    fetched: i64,
    tv_ids: HashSet<u32>,
    /// the tv and ona entries of a show, one per season or cour
    anilist_ids: HashMap<u32, Vec<u32>>,
}

#[derive(Deserialize)]
struct ListEntry {
    themoviedb_id: Option<TmdbIds>,
    anilist_id: Option<u32>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Deserialize)]
struct TmdbIds {
    tv: Option<u32>,
}

/// which shows on tmdb are anime, and what anilist calls them.
pub struct AnimeList {
    saved: JsonFile<SavedList>,
}

impl AnimeList {
    pub fn new(data_dir: &Path) -> Self {
        for file in OLD_FILES {
            let _ = std::fs::remove_file(data_dir.join(file));
        }
        Self { saved: JsonFile::open(data_dir.join("anime_list.json")) }
    }

    pub async fn ensure_fresh(&self) {
        if self.saved.read(|list| now() - list.fetched <= DAY) {
            return;
        }
        match download_list().await {
            Ok(list) => {
                log::info!("anime list refreshed, {} shows", list.tv_ids.len());
                self.saved.update(|saved| *saved = list);
            }
            Err(e) => log::warn!("failed to refresh the anime list: {e}"),
        }
    }

    /// a show's entries on anilist, in list order.
    pub fn anilist_ids(&self, tmdb_id: u32) -> Vec<u32> {
        self.saved.read(|list| list.anilist_ids.get(&tmdb_id).cloned().unwrap_or_default())
    }

    pub fn is_anime(&self, tmdb_id: u32) -> bool {
        self.saved.read(|list| list.tv_ids.contains(&tmdb_id))
    }
}

async fn download_list() -> Result<SavedList, String> {
    let content = net::download(LIST_URL, MAX_LIST_BYTES).await?;
    let mut list = parse_list(&content)?;
    list.fetched = now();
    Ok(list)
}

fn parse_list(content: &[u8]) -> Result<SavedList, String> {
    let entries: Vec<serde_json::Value> = serde_json::from_slice(content).map_err(|e| e.to_string())?;
    let mut list = SavedList::default();
    // an entry in a shape that isn't known yet shouldn't cost all the others
    for entry in entries.into_iter().filter_map(|entry| serde_json::from_value::<ListEntry>(entry).ok()) {
        let Some(tv_id) = entry.themoviedb_id.and_then(|ids| ids.tv) else { continue };
        list.tv_ids.insert(tv_id);
        if let (Some("TV" | "ONA"), Some(anilist_id)) = (entry.kind.as_deref(), entry.anilist_id) {
            list.anilist_ids.entry(tv_id).or_default().push(anilist_id);
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shows_are_listed() {
        let list = parse_list(
            br#"[
                {"type": "TV", "anilist_id": 1, "themoviedb_id": {"tv": 10}},
                {"type": "ONA", "anilist_id": 2, "themoviedb_id": {"tv": 10}},
                {"type": "OVA", "anilist_id": 3, "themoviedb_id": {"tv": 11}},
                {"type": "MOVIE", "anilist_id": 4, "themoviedb_id": {"movie": [12]}},
                {"type": "TV", "themoviedb_id": 5},
                {"type": "TV"}
            ]"#,
        )
        .unwrap();
        assert_eq!(list.tv_ids, HashSet::from([10, 11]));
        assert_eq!(list.anilist_ids, HashMap::from([(10, vec![1, 2])]));
    }
}
