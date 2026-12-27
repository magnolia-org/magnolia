//! reading the numbers in anime release names.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::anilist::{is_latin, series, AnimeEntry};
use super::numbering::SplitSeasons;
use crate::search::release::{normalize_name, ReleaseInfo};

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
    pub split_seasons: SplitSeasons,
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
        Self { entries: layout, season_counts, split_seasons: SplitSeasons::default() }
    }

    pub fn with_split_seasons(mut self, split_seasons: SplitSeasons) -> Self {
        self.split_seasons = split_seasons;
        self
    }

    /// the layout to read the files of one torrent with. they all count tmdb's parts when the last
    /// one is closer to how many of those there are than to what aired, as a lone special isn't.
    pub fn for_files(mut self, files: &[ReleaseInfo]) -> Self {
        self.split_seasons.retain(|season, parts| {
            let numbers = files.iter().filter(|file| file.season == Some(*season)).filter_map(|file| file.episode);
            let last = numbers.max().unwrap_or_default();
            let aired = parts.values().max().copied().unwrap_or_default();
            last * 2 <= aired + parts.len() as u32
        });
        self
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

    /// the entry known only by its number, which a release calls "part 2".
    pub fn numbered_entry(&self, part: u32) -> Option<usize> {
        let number = part.to_string();
        self.entries.iter().position(|entry| entry.words.contains(&number))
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

    /// tmdb's episode as releases number it, which count what aired.
    pub fn aired_number(&self, season: u32, episode: u32) -> u32 {
        self.split_seasons.get(&season).and_then(|parts| parts.get(&episode)).copied().unwrap_or(episode)
    }

    /// how many episodes of a season aired, however many parts tmdb splits them into.
    fn aired_count(&self, season: u32) -> u32 {
        let split = self.split_seasons.get(&season).and_then(|parts| parts.values().max());
        split.or_else(|| self.season_counts.get(&season)).copied().unwrap_or_default()
    }

    /// the entry that episode `number` of a tmdb season falls in, as a release numbers it.
    pub fn entry_of_tmdb(&self, season: u32, number: u32) -> usize {
        let before: u32 =
            self.season_counts.keys().filter(|s| (1..season).contains(*s)).map(|s| self.aired_count(*s)).sum();
        let absolute = before + number;
        self.entries.iter().rposition(|e| e.offset < absolute).unwrap_or(0)
    }
}
