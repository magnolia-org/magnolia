use serde::{Deserialize, Serialize};

use super::groups::EpisodeId;
use super::magnet;
use super::ranking::MatchKind;
use super::release::ReleaseInfo;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchResult {
    pub title: String,
    pub size: String,
    #[serde(default)]
    pub size_bytes: u64,
    pub seeds: u32,
    pub peers: u32,
    pub magnet_link: String,
    /// direct .torrent download, which skips resolving the magnet over the swarm
    #[serde(default)]
    pub torrent_url: Option<String>,
    #[serde(default)]
    pub info_hash: Option<String>,
    pub provider: String,
    /// every tracker that listed this torrent
    #[serde(default)]
    pub providers: Vec<String>,
    /// unix seconds
    #[serde(default)]
    pub uploaded: Option<i64>,
    #[serde(default)]
    pub file_count: Option<u32>,
    /// uploaded by an account the tracker vouches for
    #[serde(default)]
    pub trusted: bool,
    #[serde(flatten)]
    pub release: ReleaseInfo,
    // ranking, filled in by `ranking::rank_result`
    #[serde(default)]
    pub match_kind: MatchKind,
    /// which of the episodes to download this holds, when it is a single episode
    #[serde(default)]
    pub wanted_episode: Option<EpisodeId>,
    #[serde(default)]
    pub matches_episode: bool,
    #[serde(default)]
    pub has_release_year: bool,
    #[serde(default)]
    pub title_score: f64,
    #[serde(default)]
    pub relevance: f64,
}

impl SearchResult {
    /// what duplicates from different trackers share: the info hash, else the magnet.
    pub fn key(&self) -> String {
        self.info_hash
            .clone()
            .or_else(|| magnet::extract_info_hash(&self.magnet_link))
            .unwrap_or_else(|| self.magnet_link.clone())
    }

    /// folds a duplicate listing into this one. true when anything changed.
    pub(super) fn merge(&mut self, other: Self) -> bool {
        let before = (self.providers.len(), self.seeds, self.peers, self.trusted);
        for provider in other.providers {
            if !self.providers.contains(&provider) {
                self.providers.push(provider);
            }
        }
        self.seeds = self.seeds.max(other.seeds);
        self.peers = self.peers.max(other.peers);
        self.trusted |= other.trusted;

        let mut filled_gap = false;
        if self.size_bytes == 0 && other.size_bytes > 0 {
            self.size = other.size;
            self.size_bytes = other.size_bytes;
            filled_gap = true;
        }
        filled_gap |= fill(&mut self.uploaded, other.uploaded);
        filled_gap |= fill(&mut self.file_count, other.file_count);
        filled_gap |= fill(&mut self.torrent_url, other.torrent_url);
        filled_gap |= fill(&mut self.release.subtitles, other.release.subtitles);
        filled_gap || before != (self.providers.len(), self.seeds, self.peers, self.trusted)
    }
}

/// takes over a value that was missing. true when it did.
fn fill<T>(target: &mut Option<T>, value: Option<T>) -> bool {
    let fills = target.is_none() && value.is_some();
    if fills {
        *target = value;
    }
    fills
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_merge_providers_and_seeds() {
        let mut a = SearchResult {
            seeds: 5,
            providers: vec!["A".into()],
            ..Default::default()
        };
        let b = SearchResult {
            seeds: 9,
            providers: vec!["B".into()],
            ..Default::default()
        };
        assert!(a.merge(b));
        assert_eq!(a.seeds, 9);
        assert_eq!(a.providers, vec!["A", "B"]);
    }
}
