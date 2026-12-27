//! downloading several episodes from the single releases of one group, when there is no good pack.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::passes::{PassKind, SearchPass};
use super::release::release_name;
use super::SearchResult;
use crate::anime::ShowNumbering;

/// how many groups are searched for the episodes that are still missing from them.
const MAX_GROUPS: usize = 5;

/// an episode as tmdb numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EpisodeId {
    pub season: u32,
    pub episode: u32,
}

/// the episodes that are to be downloaded, by the numbers releases may give them.
#[derive(Debug, Clone, Default)]
pub struct WantedEpisodes {
    by_season: HashMap<(u32, u32), EpisodeId>,
    /// counted from the start of an anime
    by_absolute: HashMap<u32, EpisodeId>,
}

impl WantedEpisodes {
    pub fn new(wanted: &[EpisodeId], numbering: Option<&ShowNumbering>) -> Self {
        let split_seasons = numbering.map(ShowNumbering::split_seasons).unwrap_or_default();
        let mut numbers = Self::default();
        for &id in wanted {
            let aired = split_seasons.get(&id.season).and_then(|parts| parts.get(&id.episode));
            numbers.by_season.insert((id.season, *aired.unwrap_or(&id.episode)), id);
        }
        for mapped in numbering.iter().flat_map(|numbering| &numbering.episodes) {
            let id = EpisodeId { season: mapped.season, episode: mapped.episode };
            if wanted.contains(&id) {
                numbers.by_absolute.insert(mapped.anime.absolute_episode, id);
            }
        }
        numbers
    }

    pub fn is_empty(&self) -> bool {
        self.by_season.is_empty()
    }

    pub fn in_season(&self, season: u32, episode: u32) -> Option<EpisodeId> {
        self.by_season.get(&(season, episode)).copied()
    }

    pub fn absolute(&self, episode: u32) -> Option<EpisodeId> {
        self.by_absolute.get(&episode).copied()
    }
}

/// queries for what is missing from the groups whose releases have the most seeders.
/// a tracker only lists so many results for a show, which hides many of a group's releases.
pub(super) fn build_group_passes<'a>(
    results: impl Iterator<Item = &'a SearchResult>,
    wanted: usize,
) -> Vec<SearchPass> {
    let mut groups: HashMap<String, (HashSet<EpisodeId>, &SearchResult)> = HashMap::new();
    for result in results.filter(|result| !result.release.low_quality) {
        let (Some(group), Some(episode)) = (&result.release.group, result.wanted_episode) else { continue };
        let (episodes, most_seeded) = groups.entry(group.to_lowercase()).or_insert_with(|| (HashSet::new(), result));
        episodes.insert(episode);
        if result.seeds > most_seeded.seeds {
            *most_seeded = result;
        }
    }
    let mut incomplete: Vec<_> = groups.into_iter().filter(|(_, (episodes, _))| episodes.len() < wanted).collect();
    incomplete.sort_by_key(|(group, (episodes, best))| {
        (std::cmp::Reverse((best.seeds, episodes.len())), group.clone())
    });
    incomplete
        .into_iter()
        .take(MAX_GROUPS)
        .map(|(group, (_, release))| SearchPass { kind: PassKind::Show, query: group_query(&group, release) })
        .collect()
}

/// the group and the show as the group itself names it, in plain words.
fn group_query(group: &str, release: &SearchResult) -> String {
    let resolution = release.release.resolution.as_deref().filter(|name| name.ends_with('p')).unwrap_or_default();
    let name = release_name(&release.title);
    format!("{group} {name} {resolution}")
        .split(|c: char| !c.is_alphanumeric())
        // names spell "&" out, which releases may not
        .filter(|word| !word.is_empty() && *word != "and")
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anime::{AnimeEpisode, MappedEpisode};
    use crate::search::parse_release;

    fn release(title: &str, episode: Option<u32>, seeds: u32) -> SearchResult {
        SearchResult {
            title: title.to_string(),
            seeds,
            release: parse_release(title),
            wanted_episode: episode.map(|episode| EpisodeId { season: 1, episode }),
            ..Default::default()
        }
    }

    #[test]
    fn incomplete_groups_are_searched_by_their_own_name_for_the_show() {
        let results = [
            release("[Erai-raws] New Panty & Stocking with Garterbelt - 01v2 [1080p][MultiSub]", Some(1), 80),
            release("[Erai-raws] New Panty & Stocking with Garterbelt - 02 [720p][MultiSub]", Some(2), 8),
            release("[Full] New Panty & Stocking with Garterbelt - 01 [1080p]", Some(1), 5),
            release("[Full] New Panty & Stocking with Garterbelt - 02 [1080p]", Some(2), 5),
            release("[Full] New Panty & Stocking with Garterbelt - 03 [1080p]", Some(3), 5),
            release("[Other] New Panty & Stocking with Garterbelt - 09 [1080p]", None, 900),
        ];
        let queries: Vec<_> = build_group_passes(results.iter(), 3).into_iter().map(|pass| pass.query).collect();
        assert_eq!(queries, ["erai raws new panty stocking with garterbelt 1080p"]);
    }

    /// tmdb lists two parts for each of the three episodes that aired.
    #[test]
    fn split_episodes_go_by_what_aired() {
        let episodes = (1..=6).map(|episode| {
            let aired = (episode + 1) / 2;
            let anime = AnimeEpisode {
                anilist_id: 1,
                title: String::new(),
                franchise_title: String::new(),
                titles: vec![],
                season: 1,
                episode: aired,
                absolute_episode: aired,
                episodes: Some(3),
            };
            MappedEpisode { season: 1, episode, anime }
        });
        let numbering = ShowNumbering { episodes: episodes.collect() };
        let ids = [1, 3, 5].map(|episode| EpisodeId { season: 1, episode });
        let wanted = WantedEpisodes::new(&ids, Some(&numbering));
        for (aired, id) in (1..).zip(ids) {
            assert_eq!((wanted.in_season(1, aired), wanted.absolute(aired)), (Some(id), Some(id)));
        }
        assert_eq!(wanted.in_season(1, 5), None);

        let plain = WantedEpisodes::new(&ids, None);
        assert_eq!((plain.in_season(1, 5), plain.in_season(1, 2)), (Some(ids[2]), None));
    }
}
