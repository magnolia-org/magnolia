//! a show's entries on anilist.

use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::dates::{days_from_civil, DAY};
use crate::net::{self, MEGABYTE};

const ANILIST_URL: &str = "https://graphql.anilist.co";
const ANILIST_QUERY: &str = "query ($ids: [Int]) { Page(perPage: 50) { media(id_in: $ids, type: ANIME) { \
    id format episodes status title { romaji english } synonyms \
    startDate { year month day } endDate { year month day } \
    airingSchedule(perPage: 50) { nodes { episode airingAt } } } } }";
const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_ANSWER_BYTES: usize = 8 * MEGABYTE;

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

/// the entries that number episodes (tv, tv short, ona), in airing order.
pub(super) fn series(entries: &[AnimeEntry]) -> Vec<&AnimeEntry> {
    let mut series: Vec<&AnimeEntry> = entries
        .iter()
        .filter(|e| matches!(e.format.as_str(), "TV" | "TV_SHORT" | "ONA"))
        .collect();
    series.sort_by_key(|e| e.start.unwrap_or(i64::MAX));
    series
}

/// whether a name is written in letters western releases use.
pub(super) fn is_latin(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii() || matches!(c, 'ā' | 'ē' | 'ī' | 'ō' | 'ū' | '’'))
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

pub(super) async fn fetch_entries(ids: &[u32]) -> Result<Vec<AnimeEntry>, String> {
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
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|e| format!("anilist can't be reached: {}", net::describe(e)))?;
    if !response.status().is_success() {
        return Err(format!("anilist answered with {}", response.status()));
    }
    let answer = net::read_body(response, MAX_ANSWER_BYTES).await?;
    let parsed: Response = serde_json::from_slice(&answer).map_err(|e| format!("anilist's answer makes no sense: {e}"))?;
    Ok(parsed.data.page.media.into_iter().map(AnimeEntry::from).collect())
}
