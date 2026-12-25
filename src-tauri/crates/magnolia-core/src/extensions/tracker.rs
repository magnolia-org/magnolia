//! searching with a tracker extension.

use rhai::Dynamic;
use serde::{Deserialize, Serialize};

use super::host_api::{format_size, html_unescape, magnet_from_hash};
use super::{engine, LoadedExtension};
use crate::anime::AnimeEpisode;
use crate::dates::parse_date;
use crate::net;
use crate::search::ranking::parse_size;
use crate::search::release::normalize_resolution;
use crate::search::{magnet, parse_release, PassKind, SearchResult, Subtitles};

/// what `search(ctx)` gets to know.
#[derive(Debug, Clone, Serialize)]
pub struct TrackerSearch {
    /// ready to send
    pub query: String,
    pub kind: PassKind,
    /// the bare show or movie name, for trackers that build their own queries
    pub title: String,
    /// where the episode falls in anilist's numbering, for anime
    pub anime: Option<AnimeEpisode>,
    pub year: Option<u32>,
    pub media_type: Option<String>,
    pub imdb_id: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

/// blocks until the tracker answered.
pub fn search(extension: &LoadedExtension, search: &TrackerSearch) -> Result<Vec<SearchResult>, String> {
    let manifest = &extension.manifest;
    let provider = manifest.tracker_name.as_ref().unwrap_or(&manifest.name);
    let results: Vec<ScriptSearchResult> = engine::call_for_list(extension, "search", search)?;
    Ok(results.into_iter().filter_map(|result| complete_result(result, provider)).collect())
}

#[derive(Debug, Deserialize)]
struct ScriptSearchResult {
    title: String,
    magnet_link: Option<String>,
    /// enough on its own: magnolia builds the magnet
    info_hash: Option<String>,
    /// http(s) link to the .torrent file, used before resolving the magnet
    torrent_url: Option<String>,
    size: Option<String>,
    size_bytes: Option<i64>,
    seeds: Option<i64>,
    peers: Option<i64>,
    season: Option<i64>,
    episode: Option<i64>,
    quality: Option<String>,
    encode: Option<String>,
    is_batch: Option<bool>,
    audio_codec: Option<String>,
    /// "english", "multi", "foreign", "hardcoded" or "none"
    subtitles: Option<String>,
    languages: Option<Vec<String>>,
    hdr: Option<Vec<String>>,
    group: Option<String>,
    /// unix seconds, or any date `parse_date` reads
    uploaded: Option<Dynamic>,
    file_count: Option<i64>,
    trusted: Option<bool>,
}

/// a script's result with everything it left out read from the title.
fn complete_result(raw: ScriptSearchResult, provider: &str) -> Option<SearchResult> {
    let title = html_unescape(raw.title.trim());
    if title.is_empty() {
        return None;
    }
    let hash = raw
        .info_hash
        .map(|h| h.trim().to_lowercase())
        .filter(|h| h.len() >= 32 && h.chars().all(|c| c.is_ascii_alphanumeric()));
    let magnet_link = match (raw.magnet_link.filter(|m| m.starts_with("magnet:")), &hash) {
        (Some(link), _) => link,
        (None, Some(hash)) => magnet_from_hash(hash, &title),
        (None, None) => return None,
    };
    let info_hash = hash.or_else(|| magnet::extract_info_hash(&magnet_link));

    let mut release = parse_release(&title);
    let positive = |v: Option<i64>| v.filter(|v| *v > 0).map(|v| v as u32);
    if let Some(season) = positive(raw.season) {
        release.season = Some(season);
    }
    if let Some(episode) = positive(raw.episode) {
        release.episode = Some(episode);
    }
    if let Some(is_batch) = raw.is_batch {
        release.is_batch = is_batch;
    }
    if let Some(resolution) = raw.quality.as_deref().and_then(normalize_resolution) {
        release.resolution = Some(resolution);
    }
    release.video_codec = release.video_codec.or(raw.encode);
    release.audio_codec = release.audio_codec.or(raw.audio_codec);
    if let Some(subs) = raw.subtitles.as_deref().and_then(Subtitles::parse) {
        // a tracker's own category beats a guess from the name, except burned in subtitles
        if release.subtitles != Some(Subtitles::Hardcoded) {
            release.subtitles = Some(subs);
        }
    }
    for lang in raw.languages.unwrap_or_default() {
        if !release.languages.contains(&lang) {
            release.languages.push(lang);
        }
    }
    if let Some(hdr) = raw.hdr.filter(|h| !h.is_empty()) {
        release.hdr = hdr;
    }
    if raw.group.is_some() {
        release.group = raw.group;
    }

    let size_bytes = raw.size_bytes.filter(|b| *b > 0).map(|b| b as u64);
    let size = match (raw.size.filter(|s| !s.trim().is_empty()), size_bytes) {
        (Some(size), _) => size,
        (None, Some(bytes)) => format_size(bytes as i64),
        (None, None) => "Unknown".to_string(),
    };
    let uploaded = raw.uploaded.and_then(|d| {
        if let Ok(n) = d.as_int() {
            return Some(n);
        }
        parse_date(&d.into_string().ok()?)
    });

    Some(SearchResult {
        size_bytes: size_bytes.unwrap_or_else(|| parse_size(&size)),
        size,
        seeds: raw.seeds.unwrap_or(0).max(0) as u32,
        peers: raw.peers.unwrap_or(0).max(0) as u32,
        magnet_link,
        torrent_url: raw
            .torrent_url
            .map(|u| u.trim().to_string())
            .filter(|u| net::is_web_url(u)),
        info_hash,
        provider: provider.to_string(),
        providers: vec![provider.to_string()],
        uploaded: uploaded.filter(|t| *t > 0),
        file_count: positive(raw.file_count),
        trusted: raw.trusted.unwrap_or(false),
        release,
        title,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_from_a_bare_info_hash_get_a_magnet() {
        let raw: ScriptSearchResult = serde_json::from_value(serde_json::json!({
            "title": "Show S01E02 1080p",
            "info_hash": "0123456789ABCDEF0123456789ABCDEF01234567",
            "size_bytes": 1048576,
            "seeds": 3,
            "subtitles": "english",
            "file_count": 1,
            "trusted": true,
        }))
        .unwrap();
        let r = complete_result(raw, "Test").unwrap();
        assert!(r.magnet_link.starts_with("magnet:?xt=urn:btih:0123456789abcdef"));
        assert_eq!(r.info_hash.as_deref(), Some("0123456789abcdef0123456789abcdef01234567"));
        assert_eq!(r.release.episode, Some(2));
        assert_eq!(r.release.subtitles, Some(Subtitles::English));
        assert_eq!(r.size, "1.00 MB");
        assert_eq!(r.providers, vec!["Test"]);
    }
}
