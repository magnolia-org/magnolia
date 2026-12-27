//! scores search results against what the user is about to watch. every result
//! is scored on its own, so results can be ranked as they stream in.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

use super::groups::{EpisodeId, WantedEpisodes};
use super::release::{normalize_name, release_name, ReleaseInfo, Scope, Subtitles};
use crate::anime::{AnimeEpisode, ShowLayout};
use super::SearchResult;

/// what the results are being ranked for.
#[derive(Debug, Clone, Default)]
pub struct RankContext {
    pub is_movie: bool,
    pub is_anime: bool,
    /// the searched name, normalized with `release::normalize_name`
    pub title: String,
    pub release_year: Option<u32>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    /// other names of the title (romaji, english), normalized; releases may use any of them
    pub alt_titles: Vec<String>,
    /// where the episode falls in anilist's numbering, for anime
    pub anime: Option<AnimeEpisode>,
    /// how the anime's entries and tmdb seasons line up
    pub anime_layout: ShowLayout,
    pub wanted: WantedEpisodes,
}

/// how a result relates to the requested movie or episode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchKind {
    #[default]
    Unknown,
    /// the episode itself, or the movie from the right year
    Exact,
    /// a batch that holds the episode
    Pack,
    /// another episode, season or year
    Mismatch,
}

/// bytes in a human size like "1.4 GiB". unknown units count as bytes.
pub fn parse_size(size: &str) -> u64 {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^([\d.,]+)\s*(\w+)?$").unwrap());
    let Some(c) = re.captures(size.trim()) else { return 0 };
    let Ok(value) = c[1].replace(',', "").parse::<f64>() else { return 0 };
    let unit: f64 = match c.get(2).map_or("B", |m| m.as_str()).to_ascii_uppercase().as_str() {
        "KB" | "KIB" => 1024.0,
        "MB" | "MIB" => 1024f64.powi(2),
        "GB" | "GIB" => 1024f64.powi(3),
        "TB" | "TIB" => 1024f64.powi(4),
        _ => 1.0,
    };
    (value * unit) as u64
}

fn within(value: u32, start: Option<u32>, end: Option<u32>) -> bool {
    match (start, end) {
        (Some(s), Some(e)) => (s..=e).contains(&value),
        (Some(s), None) => s == value,
        _ => false,
    }
}

/// how a release relates to season `season`, episode `episode`.
pub fn episode_match(info: &ReleaseInfo, season: u32, episode: u32) -> MatchKind {
    // releases without a season number are usually numbered from the first season
    let season_matches = |s: Option<u32>| match s {
        Some(s) => Some(s == season),
        None if season == 1 => Some(true),
        None => None,
    };
    match info.scope {
        Scope::Episode => match (season_matches(info.season), info.episode) {
            (Some(true), Some(e)) if e == episode => MatchKind::Exact,
            (None, Some(e)) if e == episode => MatchKind::Unknown,
            (None, _) => MatchKind::Unknown,
            _ => MatchKind::Mismatch,
        },
        Scope::Episodes => match season_matches(info.season) {
            Some(true) if within(episode, info.episode, info.episode_end) => MatchKind::Pack,
            None => MatchKind::Unknown,
            _ => MatchKind::Mismatch,
        },
        Scope::Season => match season_matches(info.season) {
            Some(true) => MatchKind::Pack,
            None => MatchKind::Unknown,
            Some(false) => MatchKind::Mismatch,
        },
        Scope::Seasons if within(season, info.season, info.season_end) => MatchKind::Pack,
        Scope::Seasons => MatchKind::Mismatch,
        Scope::Complete => MatchKind::Pack,
        Scope::Unknown => MatchKind::Unknown,
    }
}

/// how the numbers in an anime release count.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Numbering {
    /// tmdb's seasons and episodes
    Tmdb(u32),
    /// counted on from this many episodes into the show's anilist entries
    From(u32),
}

/// reads a release's season and episodes ("S02E25", "S2 - 05", "Egypt-hen - 01"). a season
/// tmdb has is taken as tmdb's, then as the index of an anilist entry; otherwise, or when
/// the name says it is another entry, episodes count from the start of the entry it names.
fn read_numbering(season: Option<u32>, first: u32, last: u32, named: usize, layout: &ShowLayout) -> Numbering {
    if let Some(s) = season {
        let names_it = |entry: usize| named == 0 || named == entry;
        if layout.has_tmdb_episode(s, last) && names_it(layout.entry_of_tmdb(s, first)) {
            return Numbering::Tmdb(s);
        }
        let k = s.saturating_sub(1) as usize;
        if let Some(entry) = layout.entries.get(k).filter(|_| s >= 1 && names_it(k)) {
            if entry.episodes.is_none_or(|n| last <= n) {
                return Numbering::From(entry.offset);
            }
        }
    }
    let offset = layout.offset(named);
    // "part 2 - 13" after twelve episodes of part 1 still counts from the start of the show
    let is_last = named + 1 == layout.entries.len();
    let runs_over = layout.entries.get(named).and_then(|entry| entry.episodes).is_some_and(|n| last > n);
    let counts_on = is_last && runs_over && first > offset;
    Numbering::From(if counts_on { 0 } else { offset })
}

/// the entry a release is about. "part 2" only counts when nothing else in the name says more.
fn entry_named_by(info: &ReleaseInfo, title: &str, layout: &ShowLayout) -> usize {
    match (layout.named_entry(title), info.season, info.part) {
        (0, None, Some(part)) if part > 1 => layout.numbered_entry(part).unwrap_or(0),
        (named, ..) => named,
    }
}

/// how an anime release relates to tmdb episode `tmdb` (season, episode), which anilist
/// numbers as `anime`. fansubs number by tmdb ("S02E25"), by anilist entry ("Egypt-hen - 01",
/// "S2 - 05"), from the start of the show ("- 51") or on from an earlier entry they name
/// ("Stardust Crusaders - 25"), and a release has to be read one way throughout.
pub fn anime_match(info: &ReleaseInfo, title: &str, anime: &AnimeEpisode, tmdb: (u32, u32), layout: &ShowLayout) -> MatchKind {
    let wanted = anime.season.saturating_sub(1) as usize;
    let named = entry_named_by(info, title, layout);
    // a name that points at an unrelated entry (diamond is unbreakable for an egypt-hen
    // episode) rules the release out whatever its numbers say
    let elsewhere = named != wanted && named != 0 && !layout.related(named, wanted);
    let holds = |hit: bool, kind: MatchKind| if hit { kind } else { MatchKind::Mismatch };
    match info.scope {
        Scope::Episode | Scope::Episodes => {
            let Some(first) = info.episode else { return MatchKind::Unknown };
            let last = info.episode_end.filter(|e| *e >= first).unwrap_or(first);
            let kind = if info.scope == Scope::Episode { MatchKind::Exact } else { MatchKind::Pack };
            match read_numbering(info.season, first, last, named, layout) {
                Numbering::Tmdb(s) => {
                    let number = layout.aired_number(s, tmdb.1);
                    holds(s == tmdb.0 && (first..=last).contains(&number), kind)
                }
                Numbering::From(offset) => {
                    holds((offset + first..=offset + last).contains(&anime.absolute_episode), kind)
                }
            }
        }
        _ if elsewhere => MatchKind::Mismatch,
        Scope::Season => match info.season {
            Some(s) if layout.has_tmdb_season(s) || layout.entries.is_empty() => {
                if s != tmdb.0 {
                    MatchKind::Mismatch
                } else if named == 0 || named == wanted {
                    MatchKind::Pack
                } else {
                    // "stardust crusaders S02" may stop where egypt-hen starts
                    MatchKind::Unknown
                }
            }
            Some(s) => holds(s as usize == wanted + 1, MatchKind::Pack),
            None if named == wanted => MatchKind::Pack,
            None => MatchKind::Unknown,
        },
        Scope::Seasons => {
            let tmdb_seasons = info.season.is_some_and(|s| layout.has_tmdb_season(s))
                && info.season_end.is_none_or(|s| layout.has_tmdb_season(s));
            let season = if tmdb_seasons || layout.entries.is_empty() { tmdb.0 } else { anime.season };
            holds(within(season, info.season, info.season_end), MatchKind::Pack)
        }
        Scope::Complete => MatchKind::Pack,
        Scope::Unknown if named != 0 && named == wanted => MatchKind::Pack,
        Scope::Unknown => MatchKind::Unknown,
    }
}

/// the episode to download that a single release holds.
fn wanted_episode(result: &SearchResult, ctx: &RankContext) -> Option<EpisodeId> {
    let info = &result.release;
    let episode = info.episode.filter(|_| info.scope == Scope::Episode && !ctx.wanted.is_empty())?;
    if ctx.anime.is_none() {
        return ctx.wanted.in_season(info.season.unwrap_or(1), episode).filter(|_| result.title_score >= 0.5);
    }
    let layout = &ctx.anime_layout;
    let named = entry_named_by(info, &result.title, layout);
    match read_numbering(info.season, episode, episode, named, layout) {
        Numbering::Tmdb(season) => ctx.wanted.in_season(season, episode),
        Numbering::From(offset) => ctx.wanted.absolute(offset + episode),
    }
}

fn movie_match(result: &SearchResult, ctx: &RankContext) -> MatchKind {
    if !matches!(result.release.scope, Scope::Unknown | Scope::Complete) {
        // an episode or season of a show that shares the movie's name
        return MatchKind::Mismatch;
    }
    let Some(year) = ctx.release_year else { return MatchKind::Unknown };
    if result.title.contains(&year.to_string()) {
        return MatchKind::Exact;
    }
    match result.release.year {
        // a year that is part of the name itself ("blade runner 2049") says nothing
        Some(other) if !ctx.title.split(' ').any(|w| w == other.to_string()) => {
            // releases a year off are usually the same film dated by festival or by release
            if other.abs_diff(year) <= 1 {
                MatchKind::Unknown
            } else {
                MatchKind::Mismatch
            }
        }
        _ => MatchKind::Unknown,
    }
}

/// how closely the name at the front of a release matches the searched name, 0 to 1.
pub fn title_score(wanted: &str, title: &str) -> f64 {
    let wanted = normalize_name(wanted);
    let name = release_name(title);
    if wanted.is_empty() || name.is_empty() {
        return 0.5;
    }
    if name == wanted {
        return 1.0;
    }
    if name.starts_with(&format!("{} ", wanted)) {
        return 0.85;
    }
    if format!(" {} ", name).contains(&format!(" {} ", wanted)) {
        return 0.6;
    }
    let words: Vec<&str> = wanted.split(' ').collect();
    let name_words: Vec<&str> = name.split(' ').collect();
    let found = words.iter().filter(|w| name_words.contains(w)).count();
    if found == words.len() {
        0.45
    } else {
        0.4 * found as f64 / words.len() as f64
    }
}

const THIN_SWARM_SEEDS: u32 = 5;

fn resolution_bonus(resolution: Option<&str>) -> f64 {
    match resolution {
        Some("1080p") => 6.0,
        Some("4K") => 5.0,
        Some("1440p") => 3.0,
        Some("720p") => 2.0,
        Some("8K") => 1.0,
        Some("SD") => -6.0,
        _ => 0.0,
    }
}

/// fills in the ranking fields of one result. relevance favours well seeded
/// releases of the right episode or movie, with the right name.
pub fn rank_result(r: &mut SearchResult, ctx: &RankContext) {
    if r.size_bytes == 0 {
        r.size_bytes = parse_size(&r.size);
    }
    r.match_kind = if ctx.is_movie {
        movie_match(r, ctx)
    } else {
        match (ctx.season.filter(|s| *s > 0), ctx.episode.filter(|e| *e > 0)) {
            (Some(s), Some(e)) => {
                // anime releases are read in tmdb's or anilist's numbering, whichever the name
                // follows, which already covers what a plain tmdb reading would say
                match &ctx.anime {
                    Some(anime) => anime_match(&r.release, &r.title, anime, (s, e), &ctx.anime_layout),
                    None => episode_match(&r.release, s, e),
                }
            }
            _ => MatchKind::Unknown,
        }
    };
    r.title_score = ctx
        .alt_titles
        .iter()
        .map(|t| title_score(t, &r.title))
        .fold(title_score(&ctx.title, &r.title), f64::max);
    // the right episode of what is probably another show ("the bad guys breaking in")
    // can't be called a match. anime names vary too much between romaji and english to tell
    if !ctx.is_anime && r.title_score < 0.5 && matches!(r.match_kind, MatchKind::Exact | MatchKind::Pack) {
        r.match_kind = MatchKind::Unknown;
    }
    r.wanted_episode = wanted_episode(r, ctx);
    r.matches_episode = !ctx.is_movie && matches!(r.match_kind, MatchKind::Exact | MatchKind::Pack);
    r.has_release_year = ctx.is_movie && r.match_kind == MatchKind::Exact;

    let mut score = (1.0 + r.seeds as f64).ln() * 12.0 + (1.0 + r.peers as f64).ln() * 3.0;
    score += match r.match_kind {
        MatchKind::Exact => 40.0,
        // an anime batch of the part holds the whole run, played and tracked file by file
        MatchKind::Pack if ctx.is_anime && r.release.scope != Scope::Complete => 46.0,
        MatchKind::Pack if r.release.scope == Scope::Complete => 28.0,
        MatchKind::Pack => 32.0,
        MatchKind::Unknown => 0.0,
        MatchKind::Mismatch => -60.0,
    };
    // anime trackers name shows in romaji, so an english title is a weak signal there
    let title_weight = if ctx.is_anime { 15.0 } else { 45.0 };
    score -= (1.0 - r.title_score) * title_weight;
    if r.release.low_quality {
        score -= 80.0;
    }
    // raws and subtitles in another language are rarely what an anime search is after
    if ctx.is_anime && matches!(r.release.subtitles, Some(Subtitles::Foreign | Subtitles::None)) {
        score -= 20.0;
    }
    if r.release.upscaled {
        score -= 10.0;
    }
    if r.seeds == 0 {
        score -= 25.0;
    } else if r.seeds < THIN_SWARM_SEEDS {
        // a stream starts slowly from a handful of seeds, so a thinly seeded episode falls
        // below a well seeded pack that holds it
        score -= (THIN_SWARM_SEEDS - r.seeds) as f64 * 4.0;
    }
    if r.trusted {
        score += 4.0;
    }
    if r.release.repack {
        score += 1.0;
    }
    score += resolution_bonus(r.release.resolution.as_deref());
    r.relevance = score;
}

#[cfg(test)]
mod tests {
    use super::super::release::parse_release;
    use super::*;

    /// whether a result holds the requested episode, directly or as part of a batch.
    fn matches_episode(result: &SearchResult, season: u32, episode: u32) -> bool {
        matches!(episode_match(&result.release, season, episode), MatchKind::Exact | MatchKind::Pack)
    }

    fn result(title: &str, seeds: u32, size: &str) -> SearchResult {
        SearchResult {
            title: title.to_string(),
            size: size.to_string(),
            seeds,
            magnet_link: String::new(),
            provider: "test".to_string(),
            release: parse_release(title),
            ..Default::default()
        }
    }

    fn tv(title: &str, season: u32, episode: u32) -> RankContext {
        RankContext {
            title: normalize_name(title),
            season: Some(season),
            episode: Some(episode),
            ..Default::default()
        }
    }

    #[test]
    fn sizes_parse_with_binary_and_decimal_units() {
        assert_eq!(parse_size("1 KiB"), 1024);
        assert_eq!(parse_size("1.5 GB"), (1.5 * 1024f64.powi(3)) as u64);
        assert_eq!(parse_size("2048"), 2048);
        assert_eq!(parse_size("Unknown"), 0);
    }

    #[test]
    fn episode_matching_accepts_exact_and_season_batches() {
        assert!(matches_episode(&result("Show S01E05 1080p", 1, "1 GB"), 1, 5));
        assert!(!matches_episode(&result("Show S01E06 1080p", 1, "1 GB"), 1, 5));
        assert!(matches_episode(&result("Show Season 1 Complete", 1, "1 GB"), 1, 5));
        assert!(!matches_episode(&result("Show Season 2 Complete", 1, "1 GB"), 1, 5));
        assert!(matches_episode(&result("Show S01-S03 1080p", 1, "1 GB"), 2, 5));
        assert!(matches_episode(&result("[Group] Show - 05 (1080p)", 1, "1 GB"), 1, 5));
        assert!(matches_episode(&result("[Group] Show S2 (01-10) (1080p)", 1, "1 GB"), 2, 5));
        assert!(!matches_episode(&result("[Group] Show S2 (01-10) (1080p)", 1, "1 GB"), 2, 11));
    }

    #[test]
    fn titles_score_by_how_closely_the_name_matches() {
        assert_eq!(title_score("Breaking Bad", "Breaking.Bad.S01E05.720p"), 1.0);
        assert!(title_score("Breaking Bad", "The Bad Guys Breaking In S01E05") < 0.5);
        assert!(title_score("Dune", "Dune Part Two 2024 1080p") > 0.8);
    }

    #[test]
    fn ranking_prefers_the_right_episode_over_seeds() {
        let ctx = tv("Breaking Bad", 1, 5);
        let mut exact = result("Breaking Bad S01E05 1080p WEB-DL", 20, "1 GB");
        let mut other = result("Breaking Bad S01E06 1080p WEB-DL", 400, "1 GB");
        let mut wrong_show = result("The Bad Guys Breaking In S01E05 1080p", 50, "1 GB");
        rank_result(&mut exact, &ctx);
        rank_result(&mut other, &ctx);
        rank_result(&mut wrong_show, &ctx);
        assert_eq!(exact.match_kind, MatchKind::Exact);
        assert_eq!(other.match_kind, MatchKind::Mismatch);
        assert!(exact.relevance > other.relevance);
        assert!(exact.relevance > wrong_show.relevance);
        assert_eq!(wrong_show.match_kind, MatchKind::Unknown);
    }

    #[test]
    fn well_seeded_packs_beat_thinly_seeded_episodes() {
        let ctx = tv("Breaking Bad", 1, 5);
        let rank = |title: &str, seeds: u32| {
            let mut r = result(title, seeds, "1 GB");
            rank_result(&mut r, &ctx);
            r
        };
        let pack = rank("Breaking Bad S01 1080p WEB-DL", 25);
        assert_eq!(pack.match_kind, MatchKind::Pack);
        for seeds in 1..=3 {
            let thin = rank("Breaking Bad S01E05 1080p WEB-DL", seeds);
            assert!(pack.relevance > thin.relevance, "{seeds} seeds");
        }
        let healthy = rank("Breaking Bad S01E05 1080p WEB-DL", 20);
        assert!(healthy.relevance > pack.relevance);
    }

    fn jojo_ctx(season: u32, episode: u32) -> RankContext {
        use crate::anime::numbering::tests::{jojo, jojo_counts};
        let entries = jojo();
        let layout = ShowLayout::new(&entries, jojo_counts());
        let tmdb = crate::anime::TmdbEpisode {
            season,
            episode,
            season_episode_counts: jojo_counts(),
            air_date: None,
        };
        RankContext {
            title: normalize_name("JoJo's Bizarre Adventure"),
            alt_titles: vec![normalize_name("JoJo no Kimyou na Bouken")],
            is_anime: true,
            season: Some(season),
            episode: Some(episode),
            anime: crate::anime::numbering::map_episode(&entries, &tmdb),
            anime_layout: layout,
            ..Default::default()
        }
    }

    fn kind_for(ctx: &RankContext, title: &str) -> MatchKind {
        let mut r = result(title, 10, "1 GB");
        rank_result(&mut r, ctx);
        r.match_kind
    }

    #[test]
    fn jojo_second_season_is_read_one_numbering_at_a_time() {
        // tmdb s02e25 is the first episode of anilist's egypt-hen entry
        let ctx = jojo_ctx(2, 25);
        let kind = |t: &str| kind_for(&ctx, t);
        assert_eq!(kind("JoJo's Bizarre Adventure (2012) S02E25.mkv"), MatchKind::Exact);
        assert_eq!(kind("[Erai-raws] JoJo no Kimyou na Bouken: Stardust Crusaders - Egypt-hen - 01 [1080p]"), MatchKind::Exact);
        assert_eq!(kind("[HorribleSubs] JoJo's Bizarre Adventure - Stardust Crusaders - 25 [720p].mkv"), MatchKind::Exact);
        assert_eq!(kind("[Group] JoJo no Kimyou na Bouken - 51 [1080p]"), MatchKind::Exact);
        assert_eq!(kind("[Group] JoJo's Bizarre Adventure - Stardust Crusaders - Egypt Arc S02 - E01"), MatchKind::Exact);
        // diamond is unbreakable's first episode, by tmdb or by name
        assert_eq!(kind("JoJo's Bizarre Adventure (2012) S03E01.mkv"), MatchKind::Mismatch);
        assert_eq!(kind("[Erai-raws] JoJo no Kimyou na Bouken: Diamond wa Kudakenai - 01 [1080p]"), MatchKind::Mismatch);
        assert_eq!(kind("JoJo's Bizarre Adventure (2012) S02E01.mkv"), MatchKind::Mismatch);
        assert_eq!(kind("[Reaktor] JoJo's Bizarre Adventure - Stardust Crusaders S02 - E01 [1080p][x265][10-bit].mkv"), MatchKind::Mismatch);
        assert_eq!(kind("[Erai-raws] JoJo no Kimyou na Bouken (TV) - 01 ~ 26 [1080p][Multiple Subtitle]"), MatchKind::Mismatch);
        assert_eq!(kind("[Group] JoJo no Kimyou na Bouken: Stardust Crusaders - Egypt-hen (01-24) [BD]"), MatchKind::Pack);
        assert_eq!(kind("[Group] JoJo's Bizarre Adventure S02 [1080p]"), MatchKind::Pack);
        // reaktor's stardust crusaders S02 stops where egypt-hen starts
        assert_eq!(kind("[Reaktor] JoJo's Bizarre Adventure - Stardust Crusaders S02 [1080p][BD][x265][10-bit]"), MatchKind::Unknown);
        assert_eq!(kind("[V2] JoJo's Bizarre Adventure (S01-05) (Part 01-06) [BD] [1080p]"), MatchKind::Pack);
        assert_eq!(kind("[Erai-raws] JoJo no Kimyou na Bouken: Diamond wa Kudakenai [Batch]"), MatchKind::Mismatch);
        assert_eq!(kind("[Moozzi2] JoJo no Kimyou na Bouken Stardust Crusaders Egypt Hen (BD 1920x1080 x265-10Bit 2Audio) - TV + SP"), MatchKind::Pack);
        assert_eq!(
            kind("【悠哈璃羽字幕社】[JOJO的奇妙冒险 飙马野郎/JoJo's Bizarre Adventure: Steel Ball Run][11][1080p HEVC][CHS_JP]"),
            MatchKind::Mismatch
        );
    }

    #[test]
    fn whole_part_batches_rank_above_single_episodes() {
        let ctx = jojo_ctx(2, 25);
        let rank = |title: &str, seeds: u32| {
            let mut r = result(title, seeds, "1 GB");
            rank_result(&mut r, &ctx);
            r.relevance
        };
        let batch = rank("[Moozzi2] JoJo no Kimyou na Bouken Stardust Crusaders Egypt Hen (BD 1920x1080 x265-10Bit 2Audio) - TV + SP", 10);
        let episode = rank("[DeadFish] JoJo no Kimyou na Bouken: Stardust Crusaders - Egypt Hen - 01 [1080p][AAC].mp4", 10);
        assert!(batch > episode);
    }

    #[test]
    fn jojo_pack_files_each_hold_their_own_episode() {
        // a pack named in tmdb's numbering, as auto-assign walks it
        let counts = crate::anime::numbering::tests::jojo_counts();
        let mut files = Vec::new();
        for (season, n) in &counts {
            for e in 1..=*n {
                files.push(((*season, e), format!("JoJo's Bizarre Adventure (2012) S{:02}E{:02}.mkv", season, e)));
            }
        }
        for season in 1..=5 {
            for episode in 1..=counts[&season] {
                let ctx = jojo_ctx(season, episode);
                let anime = ctx.anime.as_ref().unwrap();
                let held: Vec<(u32, u32)> = files
                    .iter()
                    .filter(|(_, name)| {
                        anime_match(&parse_release(name), name, anime, (season, episode), &ctx.anime_layout) == MatchKind::Exact
                    })
                    .map(|(at, _)| *at)
                    .collect();
                assert_eq!(held, vec![(season, episode)], "tmdb s{season}e{episode}");
            }
        }
    }

    #[test]
    fn jojo_episodes_around_the_split() {
        let first = jojo_ctx(2, 1);
        assert_eq!(kind_for(&first, "[Reaktor] JoJo's Bizarre Adventure - Stardust Crusaders S02 - E01 [1080p].mkv"), MatchKind::Exact);
        assert_eq!(kind_for(&first, "JoJo's Bizarre Adventure (2012) S02E01.mkv"), MatchKind::Exact);
        assert_eq!(kind_for(&first, "JoJo no Kimyou na Bouken: Stardust Crusaders - Egypt-hen - 01"), MatchKind::Mismatch);

        let diamond = jojo_ctx(3, 1);
        assert_eq!(kind_for(&diamond, "JoJo's Bizarre Adventure (2012) S03E01.mkv"), MatchKind::Exact);
        assert_eq!(kind_for(&diamond, "[Erai-raws] JoJo no Kimyou na Bouken: Diamond wa Kudakenai - 01"), MatchKind::Exact);

        // fansubs count the franchise's first entry without a season, but egypt-hen's 01 isn't it
        let pilot = jojo_ctx(1, 1);
        assert_eq!(kind_for(&pilot, "[Erai-raws] JoJo no Kimyou na Bouken - 01 [1080p]"), MatchKind::Exact);
        assert_eq!(kind_for(&pilot, "JoJo no Kimyou na Bouken: Stardust Crusaders - Egypt-hen - 01"), MatchKind::Mismatch);

        // stone ocean's netflix drops: part 2 counted on from part 1 or from one
        let ocean = jojo_ctx(5, 13);
        assert_eq!(kind_for(&ocean, "JoJo's Bizarre Adventure - Stone Ocean - 13 [1080p]"), MatchKind::Exact);
        assert_eq!(kind_for(&ocean, "JoJo's Bizarre Adventure - Stone Ocean Part 2 - 01 [1080p]"), MatchKind::Exact);
        assert_eq!(kind_for(&ocean, "JoJo's Bizarre Adventure - Stone Ocean - 01 [1080p]"), MatchKind::Mismatch);
    }

    #[test]
    fn anime_releases_match_in_anilist_numbering() {
        // tmdb season 1 episode 33 is the 2nd season's episode 5
        let ctx = RankContext {
            title: normalize_name("Frieren Beyond Journey's End"),
            alt_titles: vec![normalize_name("Sousou no Frieren")],
            is_anime: true,
            season: Some(1),
            episode: Some(33),
            anime: Some(AnimeEpisode {
                anilist_id: 1,
                title: "Sousou no Frieren 2nd Season".into(),
                franchise_title: "Sousou no Frieren".into(),
                titles: vec![],
                season: 2,
                episode: 5,
                absolute_episode: 33,
                episodes: Some(10),
            }),
            anime_layout: ShowLayout {
                entries: vec![
                    crate::anime::layout::EntryLayout { offset: 0, episodes: Some(28), words: vec![] },
                    crate::anime::layout::EntryLayout { offset: 28, episodes: Some(10), words: vec!["2nd".into()] },
                ],
                season_counts: std::collections::HashMap::from([(1, 38)]),
                ..Default::default()
            },
            ..Default::default()
        };
        let kind = |title: &str| {
            let mut r = result(title, 10, "1 GB");
            rank_result(&mut r, &ctx);
            (r.match_kind, r.title_score)
        };
        assert_eq!(kind("[SubsPlease] Sousou no Frieren S2 - 05 (1080p)"), (MatchKind::Exact, 1.0));
        assert_eq!(kind("[Erai-raws] Sousou no Frieren 2nd Season - 05 [1080p]").0, MatchKind::Exact);
        assert_eq!(kind("[Group] Sousou no Frieren - 33 (1080p)").0, MatchKind::Exact);
        assert_eq!(kind("[SubsPlease] Sousou no Frieren - 05 (1080p)").0, MatchKind::Mismatch);
        assert_eq!(kind("[SubsPlease] Sousou no Frieren S2 (01-10) (1080p) [Batch]").0, MatchKind::Pack);
        assert_eq!(kind("[Group] Sousou no Frieren (01-28) [Batch]").0, MatchKind::Mismatch);
    }

    #[test]
    fn movies_match_on_release_year() {
        let ctx = RankContext {
            is_movie: true,
            title: normalize_name("Dune"),
            release_year: Some(2021),
            ..Default::default()
        };
        let mut right = result("Dune 2021 1080p BluRay", 100, "2 GB");
        let mut remake = result("Dune 1984 1080p BluRay", 100, "2 GB");
        let mut cam = result("Dune 2021 HDCAM", 300, "2 GB");
        rank_result(&mut right, &ctx);
        rank_result(&mut remake, &ctx);
        rank_result(&mut cam, &ctx);
        assert!(right.has_release_year);
        assert_eq!(remake.match_kind, MatchKind::Mismatch);
        assert!(right.relevance > remake.relevance);
        assert!(right.relevance > cam.relevance);
    }

    /// anilist splits nier's 24 episodes in two, the second known as "2nd season" and "cour 2".
    fn nier_layout() -> ShowLayout {
        let entry = |offset, words: &[&str]| crate::anime::layout::EntryLayout {
            offset,
            episodes: Some(12),
            words: words.iter().map(|w| w.to_string()).collect(),
        };
        ShowLayout {
            entries: vec![entry(0, &[]), entry(12, &["2", "2nd"])],
            season_counts: std::collections::HashMap::from([(1, 24)]),
            ..Default::default()
        }
    }

    /// the tmdb episodes of nier that a file holds.
    fn nier_episodes_in(name: &str) -> Vec<u32> {
        let layout = nier_layout();
        let holds = |episode: &u32| {
            let second = *episode > 12;
            let anime = AnimeEpisode {
                anilist_id: 1,
                title: String::new(),
                franchise_title: String::new(),
                titles: vec![],
                season: if second { 2 } else { 1 },
                episode: if second { episode - 12 } else { *episode },
                absolute_episode: *episode,
                episodes: Some(12),
            };
            anime_match(&parse_release(name), name, &anime, (1, *episode), &layout) == MatchKind::Exact
        };
        (1..=24).filter(holds).collect()
    }

    /// six parts on tmdb for the three episodes that aired.
    fn split_layout() -> ShowLayout {
        ShowLayout {
            entries: vec![crate::anime::layout::EntryLayout { offset: 0, episodes: Some(3), words: vec![] }],
            season_counts: std::collections::HashMap::from([(1, 6)]),
            split_seasons: std::collections::HashMap::from([(1, (1..=6).map(|part: u32| (part, part.div_ceil(2))).collect())]),
        }
    }

    /// the parts that a file holds.
    fn parts_in(name: &str, layout: &ShowLayout) -> Vec<u32> {
        let holds = |part: &u32| {
            let aired = part.div_ceil(2);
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
            let kind = anime_match(&parse_release(name), name, &anime, (1, *part), layout);
            matches!(kind, MatchKind::Exact | MatchKind::Pack)
        };
        (1..=6).filter(holds).collect()
    }

    #[test]
    fn episodes_that_tmdb_splits_are_numbered_as_they_aired() {
        let layout = split_layout();
        assert_eq!(parts_in("Show S01E02 1080p WEB-DL", &layout), [3, 4]);
        assert_eq!(parts_in("[Group] Show - 02 [1080p]", &layout), [3, 4]);
        assert_eq!(parts_in("Show S01E01-E02 1080p", &layout), [1, 2, 3, 4]);
        // a special that follows the last one
        assert!(parts_in("Show S01E04 1080p", &layout).is_empty());

        let files = |last| (1..=last).map(|n| parse_release(&format!("Show S01E{n:02}.mkv"))).collect::<Vec<_>>();
        let by_parts = split_layout().for_files(&files(6));
        assert_eq!(parts_in("Show S01E02.mkv", &by_parts), [2]);
        let as_aired = split_layout().for_files(&files(4));
        assert_eq!(parts_in("Show S01E02.mkv", &as_aired), [3, 4]);
    }

    #[test]
    fn packs_that_count_each_part_from_one() {
        for n in 1..=12 {
            let first = format!("[DB]NieR Automata Ver1.1a_-_{n:02}_(Dual Audio_10bit_BD1080p_x265).mkv");
            let second = format!("[DB]NieR Automata Ver1.1a Part 2_-_{n:02}_(Dual Audio_10bit_BD1080p_x265).mkv");
            assert_eq!(nier_episodes_in(&first), vec![n]);
            assert_eq!(nier_episodes_in(&second), vec![n + 12]);
        }
        for n in 13..=24 {
            assert_eq!(nier_episodes_in(&format!("[Group] NieR Automata Ver1.1a Part 2 - {n} [1080p].mkv")), vec![n]);
        }
        for n in 1..=24 {
            assert_eq!(nier_episodes_in(&format!("[Judas] NieR-Automata Ver1.1a - S01E{n:02}v2.mkv")), vec![n]);
        }
    }
}
