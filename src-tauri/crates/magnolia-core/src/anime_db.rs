//! anime numbering from anilist. tmdb often folds several cours into one season or
//! numbers a show straight through, while fansubs name each anilist entry ("2nd season")
//! and count its episodes from one, or count the whole run absolutely.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use crate::extensions::runtime::days_from_civil;
use crate::search::release::normalize_name;
use crate::Core;

const ANILIST_URL: &str = "https://graphql.anilist.co";
const ANILIST_QUERY: &str = "query ($ids: [Int]) { Page(perPage: 50) { media(id_in: $ids, type: ANIME) { \
    id format episodes status title { romaji english } synonyms \
    startDate { year month day } endDate { year month day } \
    airingSchedule(perPage: 50) { nodes { episode airingAt } } } } }";
const DAY: i64 = 86_400;
/// shows still airing get new episodes and dates, finished ones don't
const AIRING_TTL: i64 = DAY;
const FINISHED_TTL: i64 = 30 * DAY;

/// one anilist entry: a season, a cour or the whole run of a show.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnimeEntry {
    pub anilist_id: u32,
    pub format: String,
    pub episodes: Option<u32>,
    pub airing: bool,
    pub title: String,
    pub english_title: Option<String>,
    pub synonyms: Vec<String>,
    /// unix seconds
    pub start: Option<i64>,
    pub end: Option<i64>,
    /// (episode, unix seconds it aired)
    pub schedule: Vec<(u32, i64)>,
}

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

/// unix seconds for a "yyyy-mm-dd" date.
pub fn parse_ymd(date: &str) -> Option<i64> {
    let mut parts = date.trim().splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    Some(days_from_civil(y, m, d) * DAY)
}

fn is_latin(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii() || matches!(c, 'ā' | 'ē' | 'ī' | 'ō' | 'ū' | '’'))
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

/// the entries that number episodes (tv, tv short, ona), in airing order.
fn series(entries: &[AnimeEntry]) -> Vec<&AnimeEntry> {
    let mut series: Vec<&AnimeEntry> = entries
        .iter()
        .filter(|e| matches!(e.format.as_str(), "TV" | "TV_SHORT" | "ONA"))
        .collect();
    series.sort_by_key(|e| e.start.unwrap_or(i64::MAX));
    series
}

/// words that say nothing about which entry a release is ("part", "hen", "the").
const FILLER_WORDS: &[&str] = &[
    "a", "an", "and", "the", "of", "in", "to", "no", "wa", "ga", "wo", "de", "ni", "part", "season", "hen", "arc",
    "tv", "cour", "is",
];

/// one anilist entry as release names refer to it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EntryLayout {
    /// episodes of the entries before this one
    pub offset: u32,
    pub episodes: Option<u32>,
    /// words of the entry's names that the show's first entry lacks ("stardust", "egypt")
    pub words: Vec<String>,
}

/// how a show's anilist entries and tmdb seasons line up, to read the numbers in a release
/// name: tmdb's "S02E25", the entry's own "Egypt-hen - 01" or a count from a named entry
/// ("Stardust Crusaders - 25").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShowLayout {
    pub entries: Vec<EntryLayout>,
    /// episode counts of tmdb's regular seasons
    pub season_counts: HashMap<u32, u32>,
}

/// the lowercase words of a release name, tags in square brackets left out. some groups
/// bracket the name itself ("[group][jojo's bizarre adventure: steel ball run][11]"), so
/// with nothing left outside brackets every word counts.
fn release_words(title: &str) -> Vec<String> {
    let mut kept = String::new();
    let mut depth = 0;
    for c in title.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => kept.push(c),
            _ => {}
        }
    }
    let outside = normalize_name(&kept);
    let words = if outside.split(' ').filter(|w| w.chars().any(|c| c.is_alphabetic())).count() >= 2 {
        outside
    } else {
        normalize_name(title)
    };
    words.split(' ').map(String::from).collect()
}

impl ShowLayout {
    pub fn new(entries: &[AnimeEntry], season_counts: HashMap<u32, u32>) -> Self {
        let series = series(entries);
        let names = |e: &AnimeEntry| -> Vec<String> {
            std::iter::once(&e.title)
                .chain(&e.english_title)
                .chain(&e.synonyms)
                .filter(|n| is_latin(n))
                .flat_map(|n| normalize_name(n).split(' ').map(String::from).collect::<Vec<_>>())
                .collect()
        };
        let franchise: Vec<String> = series.first().map(|e| names(e)).unwrap_or_default();
        let mut offset = 0;
        let mut layout = Vec::new();
        for entry in &series {
            let mut words: Vec<String> = names(entry)
                .into_iter()
                .filter(|w| !franchise.contains(w) && !FILLER_WORDS.contains(&w.as_str()))
                .filter(|w| w.len() > 1 || w.chars().all(|c| c.is_ascii_digit()))
                .collect();
            words.sort();
            words.dedup();
            layout.push(EntryLayout { offset, episodes: entry.episodes, words });
            offset += entry.episodes.unwrap_or(0);
        }
        Self { entries: layout, season_counts }
    }

    /// the entry a release name names, by the most of its own words; the first entry when
    /// it names none. numbers ("part 2") only break ties, since "season 4" names no entry. a
    /// tie goes to the entry with fewer words, so "stardust crusaders - 25" is the first
    /// stardust crusaders entry, not its egypt sequel.
    pub fn named_entry(&self, title: &str) -> usize {
        let words = release_words(title);
        let mut best = (0, 0, usize::MAX);
        for (k, entry) in self.entries.iter().enumerate() {
            let score: usize = entry
                .words
                .iter()
                .filter(|w| words.contains(w))
                .map(|w| if w.chars().all(|c| c.is_ascii_digit()) { 1 } else { 100 })
                .sum();
            if score < 100 {
                continue;
            }
            if score > best.1 || (score == best.1 && entry.words.len() < best.2) {
                best = (k, score, entry.words.len());
            }
        }
        best.0
    }

    /// whether one entry continues the other under a longer name (egypt-hen and stardust
    /// crusaders), so naming one doesn't rule the other out.
    pub fn related(&self, a: usize, b: usize) -> bool {
        let (Some(a), Some(b)) = (self.entries.get(a), self.entries.get(b)) else { return true };
        a.words.iter().all(|w| b.words.contains(w)) || b.words.iter().all(|w| a.words.contains(w))
    }

    pub fn offset(&self, entry: usize) -> u32 {
        self.entries.get(entry).map_or(0, |e| e.offset)
    }

    pub fn has_tmdb_season(&self, season: u32) -> bool {
        self.season_counts.contains_key(&season)
    }

    /// whether tmdb has episode `episode` of season `season`.
    pub fn has_tmdb_episode(&self, season: u32, episode: u32) -> bool {
        self.season_counts.get(&season).is_some_and(|n| episode >= 1 && episode <= *n)
    }

    /// the entry a tmdb episode falls in, counting episodes from the first season.
    pub fn entry_of_tmdb(&self, season: u32, episode: u32) -> usize {
        let before: u32 = self
            .season_counts
            .iter()
            .filter(|(s, _)| **s >= 1 && **s < season)
            .map(|(_, n)| *n)
            .sum();
        let absolute = before + episode;
        self.entries.iter().rposition(|e| e.offset < absolute).unwrap_or(0)
    }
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
            entry.episodes.map_or(true, |n| local <= n).then_some(local)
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

#[derive(Deserialize)]
struct FuzzyDate {
    year: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
}

impl FuzzyDate {
    fn unix(&self) -> Option<i64> {
        Some(days_from_civil(self.year?, self.month.unwrap_or(1), self.day.unwrap_or(1)) * DAY)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Media {
    id: u32,
    format: Option<String>,
    episodes: Option<u32>,
    status: Option<String>,
    title: MediaTitle,
    #[serde(default)]
    synonyms: Vec<String>,
    start_date: Option<FuzzyDate>,
    end_date: Option<FuzzyDate>,
    airing_schedule: Option<Schedule>,
}

#[derive(Deserialize)]
struct MediaTitle {
    romaji: Option<String>,
    english: Option<String>,
}

#[derive(Deserialize)]
struct Schedule {
    nodes: Vec<ScheduleNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleNode {
    episode: u32,
    airing_at: i64,
}

impl From<Media> for AnimeEntry {
    fn from(m: Media) -> Self {
        Self {
            anilist_id: m.id,
            format: m.format.unwrap_or_default(),
            episodes: m.episodes,
            airing: matches!(m.status.as_deref(), Some("RELEASING" | "NOT_YET_RELEASED")),
            title: m.title.romaji.or(m.title.english.clone()).unwrap_or_default(),
            english_title: m.title.english,
            synonyms: m.synonyms,
            start: m.start_date.and_then(|d| d.unix()),
            end: m.end_date.and_then(|d| d.unix()),
            schedule: m
                .airing_schedule
                .map(|s| s.nodes.into_iter().map(|n| (n.episode, n.airing_at)).collect())
                .unwrap_or_default(),
        }
    }
}

async fn fetch_entries(ids: &[u32]) -> Result<Vec<AnimeEntry>, String> {
    #[derive(Deserialize)]
    struct Response {
        data: Data,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Data {
        page: Page,
    }
    #[derive(Deserialize)]
    struct Page {
        media: Vec<Media>,
    }

    let body = serde_json::json!({ "query": ANILIST_QUERY, "variables": { "ids": ids } });
    let response = reqwest::Client::new()
        .post(ANILIST_URL)
        .json(&body)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| format!("anilist request failed: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("anilist returned {}", response.status()));
    }
    let parsed: Response = response.json().await.map_err(|e| format!("anilist response: {}", e))?;
    Ok(parsed.data.page.media.into_iter().map(AnimeEntry::from).collect())
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

#[derive(Serialize, Deserialize, Clone)]
struct CachedShow {
    fetched: i64,
    entries: Vec<AnimeEntry>,
}

/// anilist entries per tmdb show, and the numbering worked out from them, kept on disk.
pub struct AnimeDb {
    file: PathBuf,
    cache: Mutex<HashMap<u32, CachedShow>>,
    numbering_file: PathBuf,
    numbering: Mutex<HashMap<u32, ShowNumbering>>,
}

fn read_json<T: serde::de::DeserializeOwned + Default>(file: &PathBuf) -> T {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default()
}

impl AnimeDb {
    pub fn new(app_data_dir: PathBuf) -> Self {
        let file = app_data_dir.join("anime_db.json");
        let numbering_file = app_data_dir.join("anime_numbering.json");
        Self {
            cache: Mutex::new(read_json(&file)),
            file,
            numbering: Mutex::new(read_json(&numbering_file)),
            numbering_file,
        }
    }

    /// the numbering last worked out for a show, used by file picking and watch tracking.
    pub fn numbering(&self, tmdb_id: u32) -> Option<ShowNumbering> {
        self.numbering.lock().ok()?.get(&tmdb_id).cloned()
    }

    fn store_numbering(&self, tmdb_id: u32, numbering: ShowNumbering) {
        let Ok(mut all) = self.numbering.lock() else { return };
        if all.get(&tmdb_id) == Some(&numbering) {
            return;
        }
        all.insert(tmdb_id, numbering);
        if let Ok(json) = serde_json::to_string(&*all) {
            if let Err(e) = std::fs::write(&self.numbering_file, json) {
                log::warn!("failed to save anime numbering: {}", e);
            }
        }
    }

    fn cached(&self, tmdb_id: u32) -> Option<Vec<AnimeEntry>> {
        let cache = self.cache.lock().ok()?;
        let show = cache.get(&tmdb_id)?;
        let ttl = if show.entries.iter().any(|e| e.airing) { AIRING_TTL } else { FINISHED_TTL };
        (now() - show.fetched < ttl).then(|| show.entries.clone())
    }

    fn store(&self, tmdb_id: u32, entries: Vec<AnimeEntry>) {
        let Ok(mut cache) = self.cache.lock() else { return };
        cache.insert(tmdb_id, CachedShow { fetched: now(), entries });
        if let Ok(json) = serde_json::to_string(&*cache) {
            if let Err(e) = std::fs::write(&self.file, json) {
                log::warn!("failed to save anime db: {}", e);
            }
        }
    }

    fn stale(&self, tmdb_id: u32) -> Option<Vec<AnimeEntry>> {
        Some(self.cache.lock().ok()?.get(&tmdb_id)?.entries.clone())
    }
}

impl Core {
    /// a show's anilist entries, or none when it isn't in the anime list or anilist can't
    /// be reached (an older copy is used then).
    async fn anime_entries(&self, tmdb_id: u32) -> Option<Vec<AnimeEntry>> {
        if let Some(entries) = self.anime_db.cached(tmdb_id) {
            return Some(entries);
        }
        let ids = self.anime_list.anilist_ids(tmdb_id).await;
        if ids.is_empty() {
            return None;
        }
        match fetch_entries(&ids).await {
            Ok(entries) => {
                self.anime_db.store(tmdb_id, entries.clone());
                Some(entries)
            }
            Err(e) => {
                log::warn!("anime numbering for tmdb {}: {}", tmdb_id, e);
                self.anime_db.stale(tmdb_id)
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
        let episode = saved
            .and_then(|n| n.get(tmdb.season, tmdb.episode).cloned())
            .map(|m| m.anime)
            .or_else(|| map_episode(&entries, tmdb))?;
        Some((episode, ShowLayout::new(&entries, counts)))
    }

    /// the layout of an anime whose numbering was saved, for picking files out of a pack.
    pub async fn anime_layout(&self, tmdb_id: u32, numbering: &ShowNumbering) -> Option<ShowLayout> {
        let entries = self.anime_entries(tmdb_id).await?;
        Some(ShowLayout::new(&entries, numbering.season_counts()))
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

    /// the episode after this one, skipping the rest of a split anime episode's file. it may
    /// run past the end of the season, which the resume target resolves.
    pub fn next_episode(&self, media_id: u32, media_type: &str, season: u32, episode: u32) -> u32 {
        match self.episode_group(media_id, media_type, season, episode).last() {
            Some((s, e)) if *s == season => e + 1,
            _ => episode + 1,
        }
    }

    /// anilist numbering for every episode of an anime, saved so file picking and watch
    /// tracking can treat split episodes as one.
    pub async fn anime_numbering(&self, tmdb_id: u32, episodes: &[TmdbEpisodeDate]) -> Option<ShowNumbering> {
        let numbering = number_show(&self.anime_entries(tmdb_id).await?, episodes);
        if numbering.episodes.is_empty() {
            return None;
        }
        self.anime_db.store_numbering(tmdb_id, numbering.clone());
        Some(numbering)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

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
