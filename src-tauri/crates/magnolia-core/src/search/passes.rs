//! which queries a search sends.

use serde::{Deserialize, Serialize};

use super::parse_release;
use crate::anime::AnimeEpisode;

/// the kind of query a search pass runs. trackers can opt out of kinds they
/// can't answer (eztv looks shows up by imdb id, so one pass is enough).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassKind {
    /// "show s01e05"
    Episode,
    /// "show s01", for season packs
    Season,
    /// the bare show name, for complete series and oddly named packs
    Show,
    Movie,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SearchPass {
    pub kind: PassKind,
    pub query: String,
}

/// the queries one search runs. shows get an episode, a season and a bare name
/// query, which together find single episodes, season packs and whole series.
pub(super) fn build_passes(
    base: &str,
    is_movie: bool,
    year: Option<u32>,
    season: Option<u32>,
    episode: Option<u32>,
) -> Vec<SearchPass> {
    let pass = |kind, query: String| SearchPass { kind, query };
    if is_movie {
        return vec![match year {
            Some(year) => pass(PassKind::Movie, format!("{} {}", base, year)),
            None => pass(PassKind::Movie, base.to_string()),
        }];
    }
    // a query that already names a season or episode is run as typed
    let typed = parse_release(base);
    if typed.season.is_some() || typed.episode.is_some() {
        return vec![pass(PassKind::Show, base.to_string())];
    }
    let mut passes = Vec::new();
    if let Some(s) = season.filter(|s| *s > 0) {
        if let Some(e) = episode.filter(|e| *e > 0) {
            passes.push(pass(PassKind::Episode, format!("{} S{:02}E{:02}", base, s, e)));
        }
        passes.push(pass(PassKind::Season, format!("{} S{:02}", base, s)));
    }
    passes.push(pass(PassKind::Show, base.to_string()));
    passes
}

/// queries in anilist's numbering, for anime trackers: fansubs name the show in romaji and
/// number episodes within each entry ("sousou no frieren 2nd season 05").
pub(super) fn build_anime_passes(anime: &AnimeEpisode) -> Vec<SearchPass> {
    let franchise = normalize_query(&anime.franchise_title);
    let entry = normalize_query(&anime.title);
    vec![
        SearchPass {
            kind: PassKind::Episode,
            query: format!("{} {:02}", entry, anime.episode),
        },
        SearchPass {
            kind: PassKind::Season,
            query: entry,
        },
        SearchPass {
            kind: PassKind::Show,
            query: franchise,
        },
    ]
}

/// a search query with punctuation trackers trip over turned into spaces.
pub(super) fn normalize_query(query: &str) -> String {
    query
        .replace(['-', ':', '_', '/'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_search_episode_season_and_name() {
        let passes = build_passes("Breaking Bad", false, Some(2008), Some(1), Some(5));
        let queries: Vec<_> = passes.iter().map(|p| (p.kind, p.query.as_str())).collect();
        assert_eq!(
            queries,
            vec![
                (PassKind::Episode, "Breaking Bad S01E05"),
                (PassKind::Season, "Breaking Bad S01"),
                (PassKind::Show, "Breaking Bad"),
            ]
        );
    }

    #[test]
    fn movies_search_with_their_year() {
        let passes = build_passes("Dune", true, Some(2021), None, None);
        assert_eq!(passes, vec![SearchPass { kind: PassKind::Movie, query: "Dune 2021".into() }]);
    }

    #[test]
    fn typed_episode_queries_run_as_typed() {
        let passes = build_passes("Breaking Bad S02", false, None, Some(1), Some(5));
        assert_eq!(passes, vec![SearchPass { kind: PassKind::Show, query: "Breaking Bad S02".into() }]);
    }

    #[test]
    fn queries_drop_punctuation() {
        assert_eq!(normalize_query("Frieren: Beyond Journey's End"), "Frieren Beyond Journey's End");
    }
}
