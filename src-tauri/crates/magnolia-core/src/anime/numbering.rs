//! placing tmdb episodes in anilist's numbering.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

use super::anilist::{is_latin, series, AnimeEntry};
use crate::dates::{parse_ymd, DAY};

/// where a tmdb episode falls in anilist's numbering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimeEpisode {
    pub anilist_id: u32,
    /// romaji title of the entry, e.g. "Sousou no Frieren 2nd Season"
    pub title: String,
    /// romaji title of the first entry, which fansubs name the show by
    pub franchise_title: String,
    /// latin-script names of the show, romaji first, for searches and title matching
    pub titles: Vec<String>,
    /// which entry of the show this is, counted from one
    pub season: u32,
    /// the episode inside that entry
    pub episode: u32,
    /// the episode counted from the start of the show
    pub absolute_episode: u32,
    pub episodes: Option<u32>,
}

/// a tmdb episode to place: its season, its number and when it aired.
#[derive(Debug, Clone, Default)]
pub struct TmdbEpisode {
    pub season: u32,
    pub episode: u32,
    /// episode counts of the regular seasons, by season number
    pub season_episode_counts: HashMap<u32, u32>,
    /// unix seconds
    pub air_date: Option<i64>,
}

impl TmdbEpisode {
    /// the episode counted from the first regular season.
    fn absolute(&self) -> u32 {
        let before: u32 = self
            .season_episode_counts
            .iter()
            .filter(|(s, _)| **s >= 1 && **s < self.season)
            .map(|(_, n)| *n)
            .sum();
        before + self.episode
    }
}

/// drops the tags anilist adds to tell entries apart, like "(TV)" or "(2012)". fansubs
/// never write them, and nyaa treats every word of a query as required.
fn strip_tags(name: &str) -> String {
    let mut out = name.trim();
    while let Some(open) = out.strip_suffix(')').and_then(|rest| rest.rfind('(')) {
        let rest = out[..open].trim_end();
        if rest.is_empty() {
            break;
        }
        out = rest;
    }
    out.to_string()
}

/// places a tmdb episode in the show's anilist entries. episode counts walk the entries in
/// airing order; an air date, when known, overrides that, since tmdb and anilist sometimes
/// disagree on what counts as an episode.
pub fn map_episode(entries: &[AnimeEntry], tmdb: &TmdbEpisode) -> Option<AnimeEpisode> {
    let series = series(entries);
    let first = *series.first()?;

    let offset_of = |k: usize| -> Option<u32> { series[..k].iter().map(|e| e.episodes).sum() };
    let absolute = tmdb.absolute();

    // walk the entries by their episode counts
    let mut by_count = series.len() - 1;
    let mut offset = 0;
    for (k, entry) in series.iter().enumerate() {
        match entry.episodes {
            Some(n) if absolute > offset + n && k + 1 < series.len() => offset += n,
            _ => {
                by_count = k;
                break;
            }
        }
    }

    // the latest entry that had started by the air date
    let by_date = tmdb.air_date.and_then(|aired| {
        series
            .iter()
            .rposition(|e| e.start.is_some_and(|start| start <= aired + 2 * DAY))
    });
    let k = by_date.unwrap_or(by_count);
    let entry = series[k];

    let from_schedule = tmdb.air_date.and_then(|aired| {
        entry
            .schedule
            .iter()
            .filter(|(_, at)| (at - aired).abs() <= 2 * DAY)
            .min_by_key(|(_, at)| (at - aired).abs())
            .map(|(ep, _)| *ep)
    });
    let local = from_schedule
        .or_else(|| {
            let offset = offset_of(k)?;
            let local = absolute.checked_sub(offset).filter(|e| *e > 0)?;
            entry.episodes.is_none_or(|n| local <= n).then_some(local)
        })
        .unwrap_or(tmdb.episode);

    let mut titles = vec![strip_tags(&first.title)];
    for name in first.english_title.iter().chain(&first.synonyms).chain(std::iter::once(&entry.title)) {
        let name = strip_tags(name);
        if is_latin(&name) && !titles.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
            titles.push(name);
        }
    }

    Some(AnimeEpisode {
        anilist_id: entry.anilist_id,
        title: strip_tags(&entry.title),
        franchise_title: strip_tags(&first.title),
        titles,
        season: k as u32 + 1,
        episode: local,
        absolute_episode: offset_of(k).map_or(absolute, |o| o + local),
        episodes: entry.episodes,
    })
}

/// a tmdb episode and when it aired, as the frontend lists them.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TmdbEpisodeDate {
    pub season: u32,
    pub episode: u32,
    #[serde(default)]
    pub air_date: Option<String>,
}

/// a tmdb episode with its place in anilist's numbering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappedEpisode {
    pub season: u32,
    pub episode: u32,
    pub anime: AnimeEpisode,
}

/// anilist numbering for every episode of a show. tmdb splits some shows into segments
/// (panty & stocking airs two or three per broadcast), so several tmdb episodes can share
/// one anilist episode, and one file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShowNumbering {
    pub episodes: Vec<MappedEpisode>,
}

/// the seasons where tmdb splits most episodes into parts, and the number each part's episode has when
/// it counts as one, which is how releases number them.
pub type SplitSeasons = HashMap<u32, BTreeMap<u32, u32>>;

impl ShowNumbering {
    /// episode counts of tmdb's regular seasons, as far as the numbering has seen them.
    pub fn season_counts(&self) -> HashMap<u32, u32> {
        let mut counts: HashMap<u32, u32> = HashMap::new();
        for m in &self.episodes {
            let count = counts.entry(m.season).or_default();
            *count = (*count).max(m.episode);
        }
        counts
    }

    pub fn get(&self, season: u32, episode: u32) -> Option<&MappedEpisode> {
        self.episodes.iter().find(|m| m.season == season && m.episode == episode)
    }

    /// the tmdb episodes sharing one anilist episode with this one, in order. just the
    /// episode itself when it isn't split.
    pub fn group(&self, season: u32, episode: u32) -> Vec<(u32, u32)> {
        let Some(this) = self.get(season, episode) else {
            return vec![(season, episode)];
        };
        self.episodes
            .iter()
            .filter(|m| m.anime.anilist_id == this.anime.anilist_id && m.anime.episode == this.anime.episode)
            .map(|m| (m.season, m.episode))
            .collect()
    }

    pub fn split_seasons(&self) -> SplitSeasons {
        let mut seasons: HashMap<u32, BTreeMap<u32, u32>> = HashMap::new();
        for mapped in &self.episodes {
            seasons.entry(mapped.season).or_default().insert(mapped.episode, mapped.anime.absolute_episode);
        }
        seasons.retain(|_, season| {
            let parts = season.len() as u32;
            let first = season.keys().next().copied().unwrap_or(1);
            let mut previous = None;
            let mut aired = 0;
            for number in season.values_mut() {
                aired += u32::from(previous.replace(*number) != Some(*number));
                *number = first + aired - 1;
            }
            // a few that share a number are a double episode or a wrong date, not parts
            parts * 2 >= aired * 3
        });
        seasons
    }

    /// every group of two or more tmdb episodes that air as one.
    pub fn split_groups(&self) -> Vec<Vec<(u32, u32)>> {
        let mut groups: Vec<Vec<(u32, u32)>> = Vec::new();
        for m in &self.episodes {
            let group = self.group(m.season, m.episode);
            if group.len() > 1 && group[0] == (m.season, m.episode) {
                groups.push(group);
            }
        }
        groups
    }
}

/// places every tmdb episode of a show in anilist's numbering. split episodes only group
/// when anilist's airing schedule ties them to one broadcast, so a season dropped in one
/// day (netflix) stays apart.
pub fn number_show(entries: &[AnimeEntry], episodes: &[TmdbEpisodeDate]) -> ShowNumbering {
    let mut counts: HashMap<u32, u32> = HashMap::new();
    for e in episodes.iter().filter(|e| e.season > 0) {
        let count = counts.entry(e.season).or_default();
        *count = (*count).max(e.episode);
    }
    let episodes = episodes
        .iter()
        .filter(|e| e.season > 0 && e.episode > 0)
        .filter_map(|e| {
            let tmdb = TmdbEpisode {
                season: e.season,
                episode: e.episode,
                season_episode_counts: counts.clone(),
                air_date: e.air_date.as_deref().and_then(parse_ymd),
            };
            Some(MappedEpisode {
                season: e.season,
                episode: e.episode,
                anime: map_episode(entries, &tmdb)?,
            })
        })
        .collect();
    let mut numbering = ShowNumbering { episodes };
    split_same_day_broadcasts(entries, &mut numbering);
    spread_schedule_gaps(entries, &mut numbering);
    numbering
}

/// anilist's schedule is often incomplete for a season released at once (one node for the
/// premiere), and tmdb sometimes dates an episode by a later drop, so air dates can pile
/// episodes onto one number or swap them. when tmdb and anilist agree on how many episodes
/// an entry has nothing is split, so its episodes simply count up in tmdb's order.
fn spread_schedule_gaps(entries: &[AnimeEntry], numbering: &mut ShowNumbering) {
    let mut by_entry: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, m) in numbering.episodes.iter().enumerate() {
        by_entry.entry(m.anime.anilist_id).or_default().push(i);
    }
    for (id, indices) in by_entry {
        let total = entries.iter().find(|e| e.anilist_id == id).and_then(|e| e.episodes);
        if total != Some(indices.len() as u32) {
            continue;
        }
        for (n, i) in indices.into_iter().enumerate() {
            let anime = &mut numbering.episodes[i].anime;
            let offset = anime.absolute_episode.saturating_sub(anime.episode);
            anime.episode = n as u32 + 1;
            anime.absolute_episode = offset + anime.episode;
        }
    }
}

/// when anilist aired several episodes on one day (a double finale), the tmdb segments of
/// that day all land on one of them; share them out in order instead.
fn split_same_day_broadcasts(entries: &[AnimeEntry], numbering: &mut ShowNumbering) {
    let mut start = 0;
    while start < numbering.episodes.len() {
        let first = &numbering.episodes[start];
        let mut end = start + 1;
        while end < numbering.episodes.len()
            && numbering.episodes[end].season == first.season
            && numbering.episodes[end].anime == first.anime
        {
            end += 1;
        }
        let run = end - start;
        let aired = entries
            .iter()
            .find(|e| e.anilist_id == first.anime.anilist_id)
            .and_then(|entry| {
                let at = entry.schedule.iter().find(|(ep, _)| *ep == first.anime.episode)?.1;
                let mut same_day: Vec<u32> = entry
                    .schedule
                    .iter()
                    .filter(|(_, t)| (t - at).abs() < DAY / 2)
                    .map(|(ep, _)| *ep)
                    .collect();
                same_day.sort_unstable();
                Some(same_day)
            })
            .unwrap_or_default();
        if aired.len() > 1 && run >= aired.len() {
            let base = numbering.episodes[start].anime.clone();
            let offset = base.absolute_episode as i64 - base.episode as i64;
            for i in 0..run {
                let ep = aired[i * aired.len() / run];
                let anime = &mut numbering.episodes[start + i].anime;
                anime.episode = ep;
                anime.absolute_episode = (offset + ep as i64) as u32;
            }
        }
        start = end;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::anime::ShowLayout;

    fn entry(id: u32, title: &str, episodes: Option<u32>, start: &str) -> AnimeEntry {
        AnimeEntry {
            anilist_id: id,
            format: "TV".into(),
            episodes,
            title: title.into(),
            start: parse_ymd(start),
            ..Default::default()
        }
    }

    fn named(id: u32, title: &str, english: &str, synonyms: &[&str], episodes: u32, start: &str) -> AnimeEntry {
        AnimeEntry {
            english_title: Some(english.into()),
            synonyms: synonyms.iter().map(|s| s.to_string()).collect(),
            ..entry(id, title, Some(episodes), start)
        }
    }

    /// jojo as anilist lists it: tmdb's second season is two entries, stardust crusaders
    /// and its egypt sequel.
    pub(crate) fn jojo() -> Vec<AnimeEntry> {
        vec![
            named(14719, "JoJo no Kimyou na Bouken (TV)", "JoJo's Bizarre Adventure (TV)",
                &["JoJo's Bizarre Adventure: Phantom Blood", "Le bizzarre avventure di JoJo (2012)", "JJBA"], 26, "2012-10-06"),
            named(20474, "JoJo no Kimyou na Bouken: Stardust Crusaders", "JoJo's Bizarre Adventure: Stardust Crusaders",
                &["JoJo's Bizarre Adventure Part 3: Stardust Crusaders", "Le bizzarre avventure di JoJo: Stardust Crusaders"], 24, "2014-04-05"),
            named(20799, "JoJo no Kimyou na Bouken: Stardust Crusaders - Egypt-hen",
                "JoJo's Bizarre Adventure: Stardust Crusaders - Battle in Egypt",
                &["JoJo no Kimyou na Bouken: Stardust Crusaders 2nd Season", "JoJo's Bizarre Adventure Part 3: Stardust Crusaders - Battle in Egypt",
                  "JoJo's Bizarre Adventure: Stardust Crusaders - Egypt Arc"], 24, "2015-01-11"),
            named(21450, "JoJo no Kimyou na Bouken: Diamond wa Kudakenai", "JoJo's Bizarre Adventure: Diamond is Unbreakable",
                &["JoJo's Bizarre Adventure Part 4: Diamond is Unbreakable"], 39, "2016-04-02"),
            named(102883, "JoJo no Kimyou na Bouken: Ougon no Kaze", "JoJo's Bizarre Adventure: Golden Wind",
                &["JoJo's Bizarre Adventure Part 5", "JoJo's Bizarre Adventure: Vento Aureo"], 39, "2018-10-06"),
            named(131942, "JoJo no Kimyou na Bouken: Stone Ocean", "JoJo's Bizarre Adventure: STONE OCEAN",
                &["JoJo's Bizarre Adventure Part 6"], 12, "2021-12-01"),
            named(146722, "JoJo no Kimyou na Bouken: Stone Ocean Part 2", "JoJo's Bizarre Adventure: STONE OCEAN Part 2",
                &["JoJo's Bizarre Adventure Part 6 (Part 2)", "JoJo's Bizarre Adventure: STONE OCEAN The Final Episodes"], 26, "2022-09-01"),
            named(190327, "JoJo no Kimyou na Bouken: Steel Ball Run - 1st STAGE", "STEEL BALL RUN JoJo's Bizarre Adventure 1st STAGE",
                &["JoJo's Bizarre Adventure: Part 7–Steel Ball Run", "SBR"], 1, "2026-03-19"),
        ]
    }

    pub(crate) fn jojo_counts() -> HashMap<u32, u32> {
        HashMap::from([(1, 26), (2, 48), (3, 39), (4, 39), (5, 38)])
    }

    #[test]
    fn only_seasons_made_of_parts_are_split() {
        let show = |first: u32, aired: &[u32]| ShowNumbering {
            episodes: (first..)
                .zip(aired)
                .map(|(episode, &aired)| MappedEpisode {
                    season: 1,
                    episode,
                    anime: AnimeEpisode {
                        anilist_id: 1,
                        title: String::new(),
                        franchise_title: String::new(),
                        titles: vec![],
                        season: 1,
                        episode: aired,
                        absolute_episode: aired,
                        episodes: None,
                    },
                })
                .collect(),
        };
        let numbers = |numbering: ShowNumbering| numbering.split_seasons().remove(&1).map(|s| s.into_values().collect());
        assert_eq!(numbers(show(1, &[1, 2, 2, 3, 3, 3])), Some(vec![1, 2, 2, 3, 3, 3]));
        assert_eq!(numbers(show(1, &[1, 2, 3, 4])), None);
        // one piece has two that share a number, in a season that starts at 1089
        assert_eq!(numbers(show(1089, &[1089, 1090, 1091, 1091, 1093])), None);
    }

    #[test]
    fn release_names_point_at_entries() {
        let layout = ShowLayout::new(&jojo(), jojo_counts());
        let named = |t: &str| layout.named_entry(t);
        assert_eq!(named("[Erai-raws] JoJo no Kimyou na Bouken (TV) - 01 ~ 26 [1080p]"), 0);
        assert_eq!(named("JoJo's Bizarre Adventure (2012) S02E25.mkv"), 0);
        assert_eq!(named("JoJo's Bizarre Adventure Season 4 - 05"), 0);
        assert_eq!(named("[HorribleSubs] JoJo's Bizarre Adventure - Stardust Crusaders - 25 [720p].mkv"), 1);
        assert_eq!(named("JoJo's Bizarre Adventure - Stardust Crusaders Egypt Arc - 01"), 2);
        assert_eq!(named("JoJo no Kimyou na Bouken: Stardust Crusaders - Egypt-hen - 01"), 2);
        assert_eq!(named("[Group] JoJo - Diamond is Unbreakable - 05 [Golden Rip]"), 3);
        assert_eq!(named("JoJo's Bizarre Adventure - Stone Ocean - 13"), 5);
        assert_eq!(named("JoJo's Bizarre Adventure - Stone Ocean Part 2 - 01"), 6);
        assert_eq!(
            named("【悠哈璃羽字幕社】[JOJO的奇妙冒险 飙马野郎/JoJo's Bizarre Adventure: Steel Ball Run][11][1080p HEVC][CHS_JP]"),
            7
        );
        assert!(layout.related(1, 2));
        assert!(!layout.related(3, 2));
        assert_eq!(layout.offset(2), 50);
        assert_eq!(layout.entry_of_tmdb(2, 24), 1);
        assert_eq!(layout.entry_of_tmdb(2, 25), 2);
        assert_eq!(layout.entry_of_tmdb(3, 1), 3);
    }

    #[test]
    fn tmdb_seasons_split_across_entries() {
        let episodes: Vec<_> = jojo_counts()
            .into_iter()
            .flat_map(|(s, n)| (1..=n).map(move |e| TmdbEpisodeDate { season: s, episode: e, air_date: None }))
            .collect();
        let numbering = number_show(&jojo(), &episodes);
        let at = |s, e| {
            let m = &numbering.get(s, e).unwrap().anime;
            (m.season, m.episode, m.absolute_episode)
        };
        assert_eq!(at(2, 24), (2, 24, 50));
        assert_eq!(at(2, 25), (3, 1, 51));
        assert_eq!(at(3, 1), (4, 1, 75));
        assert_eq!(at(5, 13), (7, 1, 165));
    }

    #[test]
    fn stray_air_dates_do_not_reorder_a_matching_entry() {
        // tmdb dates one stone ocean episode by a later netflix drop, which anilist's lone
        // schedule node lands on another episode's number
        let mut entries = jojo();
        entries[6].schedule = vec![(13, parse_ymd("2022-12-01").unwrap())];
        let mut counts: Vec<_> = jojo_counts().into_iter().collect();
        counts.sort();
        let episodes: Vec<_> = counts
            .into_iter()
            .flat_map(|(s, n)| (1..=n).map(move |e| (s, e)))
            .map(|(season, e)| TmdbEpisodeDate {
                season,
                episode: e,
                air_date: (season == 5)
                    .then(|| if e == 21 { "2022-12-01" } else if e > 12 { "2022-09-01" } else { "2021-12-01" }.into()),
            })
            .collect();
        let numbering = number_show(&entries, &episodes);
        let numbers: Vec<u32> = (13..=38).map(|e| numbering.get(5, e).unwrap().anime.episode).collect();
        assert_eq!(numbers, (1..=26).collect::<Vec<u32>>());
    }

    fn frieren() -> Vec<AnimeEntry> {
        vec![
            entry(182255, "Sousou no Frieren 2nd Season", Some(10), "2026-01-16"),
            entry(154587, "Sousou no Frieren", Some(28), "2023-09-29"),
        ]
    }

    #[test]
    fn disambiguation_tags_are_dropped() {
        assert_eq!(strip_tags("JoJo no Kimyou na Bouken (TV)"), "JoJo no Kimyou na Bouken");
        assert_eq!(strip_tags("JoJo's Bizarre Adventure (2012)"), "JoJo's Bizarre Adventure");
        assert_eq!(strip_tags("Hunter x Hunter (2011) (TV)"), "Hunter x Hunter");
        assert_eq!(strip_tags("(Not) a Title"), "(Not) a Title");
        assert_eq!(strip_tags("(TV)"), "(TV)");
    }

    #[test]
    fn one_tmdb_season_spans_two_entries() {
        // tmdb lists all 38 episodes as season one
        let tmdb = TmdbEpisode {
            season: 1,
            episode: 33,
            season_episode_counts: HashMap::from([(1, 38)]),
            air_date: None,
        };
        let mapped = map_episode(&frieren(), &tmdb).unwrap();
        assert_eq!(mapped.title, "Sousou no Frieren 2nd Season");
        assert_eq!(mapped.franchise_title, "Sousou no Frieren");
        assert_eq!((mapped.season, mapped.episode, mapped.absolute_episode), (2, 5, 33));
    }

    #[test]
    fn tmdb_seasons_matching_entries() {
        let tmdb = TmdbEpisode {
            season: 2,
            episode: 5,
            season_episode_counts: HashMap::from([(1, 28), (2, 10)]),
            air_date: None,
        };
        let mapped = map_episode(&frieren(), &tmdb).unwrap();
        assert_eq!((mapped.season, mapped.episode, mapped.absolute_episode), (2, 5, 33));
    }

    #[test]
    fn air_dates_beat_episode_counts() {
        // tmdb counts a recap episode anilist doesn't, so counting alone lands one off
        let mut entries = frieren();
        entries[0].schedule = vec![(4, parse_ymd("2026-02-06").unwrap()), (5, parse_ymd("2026-02-13").unwrap())];
        let tmdb = TmdbEpisode {
            season: 1,
            episode: 34,
            season_episode_counts: HashMap::from([(1, 39)]),
            air_date: parse_ymd("2026-02-13"),
        };
        let mapped = map_episode(&entries, &tmdb).unwrap();
        assert_eq!((mapped.season, mapped.episode), (2, 5));
    }

    #[test]
    fn split_tmdb_episodes_group_by_broadcast() {
        // tmdb splits each broadcast into segments; anilist's schedule has one per date
        let mut new_ps = entry(1, "New PANTY & STOCKING with GARTERBELT", Some(13), "2025-07-12");
        new_ps.schedule = vec![(1, parse_ymd("2025-07-12").unwrap()), (2, parse_ymd("2025-07-19").unwrap())];
        let date = |d: &str| Some(d.to_string());
        let episodes = vec![
            TmdbEpisodeDate { season: 1, episode: 1, air_date: date("2025-07-12") },
            TmdbEpisodeDate { season: 1, episode: 2, air_date: date("2025-07-12") },
            TmdbEpisodeDate { season: 1, episode: 3, air_date: date("2025-07-19") },
            TmdbEpisodeDate { season: 1, episode: 4, air_date: date("2025-07-19") },
            TmdbEpisodeDate { season: 1, episode: 5, air_date: date("2025-07-19") },
        ];
        let numbering = number_show(&[new_ps], &episodes);
        assert_eq!(numbering.group(1, 4), vec![(1, 3), (1, 4), (1, 5)]);
        assert_eq!(numbering.get(1, 2).unwrap().anime.episode, 1);
        assert_eq!(numbering.split_groups(), vec![vec![(1, 1), (1, 2)], vec![(1, 3), (1, 4), (1, 5)]]);
    }

    #[test]
    fn same_day_drops_stay_apart() {
        // a whole season released at once has no schedule to tie episodes together
        let drop = entry(1, "Show", Some(3), "2025-01-01");
        let episodes: Vec<_> = (1..=3)
            .map(|e| TmdbEpisodeDate { season: 1, episode: e, air_date: Some("2025-01-01".into()) })
            .collect();
        let numbering = number_show(&[drop], &episodes);
        assert!(numbering.split_groups().is_empty());
    }

    #[test]
    fn incomplete_schedule_does_not_group_a_drop() {
        // anilist lists only the premiere of "exception", released whole on netflix
        let mut exception = entry(135660, "exception", Some(8), "2022-10-13");
        exception.schedule = vec![(1, parse_ymd("2022-10-13").unwrap())];
        let episodes: Vec<_> = (1..=8)
            .map(|e| TmdbEpisodeDate { season: 1, episode: e, air_date: Some("2022-10-13".into()) })
            .collect();
        let numbering = number_show(&[exception], &episodes);
        assert!(numbering.split_groups().is_empty());
        let numbers: Vec<u32> = numbering.episodes.iter().map(|m| m.anime.episode).collect();
        assert_eq!(numbers, (1..=8).collect::<Vec<u32>>());
        assert_eq!(numbering.get(1, 5).unwrap().anime.absolute_episode, 5);
    }

    #[test]
    fn single_long_entry_counts_absolutely() {
        let entries = vec![entry(21, "ONE PIECE", None, "1999-10-20")];
        let tmdb = TmdbEpisode {
            season: 3,
            episode: 4,
            season_episode_counts: HashMap::from([(1, 61), (2, 16), (3, 15)]),
            air_date: None,
        };
        let mapped = map_episode(&entries, &tmdb).unwrap();
        assert_eq!((mapped.season, mapped.episode, mapped.absolute_episode), (1, 81, 81));
    }
}
