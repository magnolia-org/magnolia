//! which subtitles fit a video best. those made for another source, say a blu-ray instead of a
//! web release, are cut differently and drift, so they are only suggested when nothing else is there.

use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::{Subtitle, SubtitleRequest};
use crate::search::{normalize_name, parse_release, ReleaseInfo};

/// how many of one language are suggested, and kept at all.
const MAX_SUGGESTED: usize = 5;
const MAX_KEPT: usize = 30;

/// versions of a movie that run for another time than usual.
const CUTS: &[&str] = &["Extended", "Director's Cut", "Uncut", "Unrated", "Final Cut", "Special Edition"];

#[derive(Debug, Clone, Serialize)]
pub struct RankedSubtitle {
    #[serde(flatten)]
    pub subtitle: Subtitle,
    pub score: f64,
    /// fits the video as well as anything in its language does
    pub is_suggested: bool,
}

/// releases of one kind share their timing, whatever they are called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Disc,
    Web,
    Tv,
    Dvd,
    Cinema,
}

/// what is known about a release from all of its names.
#[derive(Default)]
struct Release {
    source: Option<Source>,
    group: Option<String>,
    service: Option<String>,
    cut: Option<String>,
    /// the words of each name
    names: Vec<HashSet<String>>,
}

impl Release {
    /// earlier names win where they disagree.
    fn read<'a>(names: impl Iterator<Item = &'a str>) -> Self {
        let mut release = Self::default();
        for name in names {
            let info = parse_release(name);
            release.source = release.source.or_else(|| source_of(&info));
            release.group = release.group.or_else(|| info.group.map(|group| group.to_lowercase()));
            release.service = release.service.or(info.service);
            release.cut = release.cut.or_else(|| info.editions.into_iter().find(|name| CUTS.contains(&name.as_str())));
            release.names.push(normalize_name(name).split(' ').map(String::from).collect());
        }
        release
    }

    /// how much the names have in common, from 0 to 1.
    fn similarity(&self, other: &Self) -> f64 {
        let pairs = self.names.iter().flat_map(|name| other.names.iter().map(move |other| (name, other)));
        let shared = pairs.map(|(a, b)| a.intersection(b).count() as f64 / a.union(b).count().max(1) as f64);
        shared.fold(0.0, f64::max)
    }
}

fn source_of(info: &ReleaseInfo) -> Option<Source> {
    if info.low_quality {
        return Some(Source::Cinema);
    }
    match info.source.as_deref() {
        Some("Remux" | "BluRay") => Some(Source::Disc),
        Some("WEB-DL" | "WEBRip" | "HDRip") => Some(Source::Web),
        Some("HDTV") => Some(Source::Tv),
        Some("DVD") => Some(Source::Dvd),
        _ => info.service.is_some().then_some(Source::Web),
    }
}

/// how well subtitles suit the video, for choosing which to suggest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// incomplete, machine translated or for another episode
    Poor,
    OtherSource,
    UnknownSource,
    SameSource,
}

/// sorted from best to worst.
pub(crate) fn rank(found: Vec<Subtitle>, request: &SubtitleRequest) -> Vec<RankedSubtitle> {
    let video = Release::read(request.release_names.iter().map(String::as_str));
    let mut ranked: Vec<(Fit, RankedSubtitle)> = found
        .into_iter()
        .map(|subtitle| {
            let names = [subtitle.release_name.as_deref(), subtitle.video_source.as_deref()];
            let release = Release::read(names.into_iter().flatten());
            let fit = fit(&subtitle, &release, &video, request);
            let score = score(&subtitle, &release, &video, fit);
            (fit, RankedSubtitle { subtitle, score, is_suggested: false })
        })
        .collect();
    ranked.sort_by(|(_, a), (_, b)| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal));

    let mut best_fits: HashMap<String, Fit> = HashMap::new();
    for (fit, ranked) in &ranked {
        let best = best_fits.entry(ranked.subtitle.lang.clone()).or_insert(*fit);
        *best = (*best).max(*fit);
    }
    let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
    ranked.retain_mut(|(fit, ranked)| {
        let lang = &ranked.subtitle.lang;
        let (kept, suggested) = counts.entry(lang.clone()).or_default();
        ranked.is_suggested = *fit == best_fits[lang] && *suggested < MAX_SUGGESTED;
        *suggested += usize::from(ranked.is_suggested);
        *kept += 1;
        ranked.is_suggested || *kept <= MAX_KEPT
    });
    ranked.into_iter().map(|(_, ranked)| ranked).collect()
}

fn fit(subtitle: &Subtitle, release: &Release, video: &Release, request: &SubtitleRequest) -> Fit {
    if subtitle.is_forced || subtitle.is_machine_translated || is_other_episode(subtitle, request) {
        return Fit::Poor;
    }
    match (release.source, video.source) {
        // nothing is known to fit better then
        (_, None) | (None, _) => Fit::UnknownSource,
        (Some(source), Some(wanted)) if source == wanted => Fit::SameSource,
        _ => Fit::OtherSource,
    }
}

/// uploads under the wrong episode happen. seasons are counted in too many ways to compare them.
fn is_other_episode(subtitle: &Subtitle, request: &SubtitleRequest) -> bool {
    let (Some(season), Some(episode)) = (request.season, request.episode) else { return false };
    let Some(info) = subtitle.release_name.as_deref().map(parse_release) else { return false };
    let Some(first) = info.episode else { return false };
    info.season == Some(season) && !(first..=info.episode_end.unwrap_or(first)).contains(&episode)
}

fn score(subtitle: &Subtitle, release: &Release, video: &Release, fit: Fit) -> f64 {
    let mut score = match fit {
        Fit::Poor => -100.0,
        Fit::OtherSource => -40.0,
        Fit::UnknownSource => 0.0,
        Fit::SameSource => 40.0,
    };
    let same = |a: &Option<String>, b: &Option<String>| a.is_some() && a == b;
    if same(&release.group, &video.group) {
        score += 25.0;
    }
    if same(&release.service, &video.service) {
        score += 10.0;
    }
    if release.cut != video.cut && !video.names.is_empty() {
        score -= 30.0;
    }
    score += 30.0 * release.similarity(video);
    // a hundred times the downloads are worth as much as a trusted uploader
    score += 5.0 * (subtitle.downloads as f64 + 1.0).log10();
    if subtitle.is_trusted {
        score += 10.0;
    }
    if let Some(rating) = subtitle.rating.filter(|rating| rating.is_finite()) {
        score += rating.clamp(1.0, 10.0) - 5.0;
    }
    if subtitle.is_hearing_impaired {
        score -= 6.0;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subtitle(release_name: &str, downloads: u64) -> Subtitle {
        Subtitle { lang: "en".into(), release_name: Some(release_name.into()), downloads, ..Default::default() }
    }

    fn rank_for(video: &str, found: Vec<Subtitle>) -> Vec<(String, bool)> {
        let release_names = if video.is_empty() { vec![] } else { vec![video.to_string()] };
        let request = SubtitleRequest { season: Some(1), episode: Some(2), release_names, ..Default::default() };
        let ranked = rank(found, &request).into_iter();
        ranked.map(|ranked| (ranked.subtitle.release_name.unwrap(), ranked.is_suggested)).collect()
    }

    #[test]
    fn only_the_same_source_is_suggested() {
        let web = "Show.S01E02.1080p.AMZN.WEB-DL.DDP5.1.H.264-FLUX";
        let disc = "Show.S01E02.720p.BluRay.x264-DEMAND";
        let found = || vec![subtitle("Show S01E02", 900_000), subtitle(web, 100), subtitle(disc, 100)];
        let ranked = rank_for("Show.S01E02.1080p.BDRip.x265-GROUP.mkv", found());
        assert_eq!(ranked, [(disc.into(), true), ("Show S01E02".into(), false), (web.into(), false)]);
        let ranked = rank_for("Show.S01E02.2160p.NF.WEBRip.x265-GROUP.mkv", found());
        assert_eq!(ranked[0], (web.into(), true));
        assert_eq!(ranked.iter().filter(|(_, suggested)| *suggested).count(), 1);
    }

    #[test]
    fn something_is_suggested_without_a_match() {
        let web = "Show.S01E02.WEB-DL-A";
        assert_eq!(rank_for("Show.S01E02.BluRay.mkv", vec![subtitle(web, 1)]), [(web.into(), true)]);
        // nothing is known about the video, so popularity decides
        let ranked = rank_for("", vec![subtitle(web, 1), subtitle("Show.S01E02.HDTV-B", 5000)]);
        assert_eq!(ranked, [("Show.S01E02.HDTV-B".into(), true), (web.into(), true)]);
    }

    #[test]
    fn the_same_release_comes_first() {
        let same = "Movie.2024.1080p.WEB-DL.DDP5.1.H.264-FLUX";
        let ranked = rank_for(
            "Movie.2024.1080p.WEB-DL.DDP5.1.H.264-FLUX.mkv",
            vec![subtitle("Movie.2024.720p.WEBRip.x264-OTHER", 200_000), subtitle(same, 50)],
        );
        assert_eq!(ranked[0].0, same);
    }

    #[test]
    fn longer_cuts_are_kept_apart() {
        let ranked = rank_for(
            "Movie.2003.Extended.1080p.BluRay.mkv",
            vec![subtitle("Movie.2003.1080p.BluRay-A", 90_000), subtitle("Movie.2003.EXTENDED.720p.BluRay-B", 90)],
        );
        assert!(ranked[0].0.contains("EXTENDED"));
    }

    #[test]
    fn poor_subtitles_come_last() {
        let forced = Subtitle { is_forced: true, ..subtitle("Show.S01E02.BluRay.Forced", 1_000_000) };
        let found = vec![forced, subtitle("Show.S01E03.BluRay-A", 1_000_000), subtitle("Show.S01E02.HDTV-B", 1)];
        let ranked = rank_for("Show.S01E02.BluRay-A.mkv", found);
        assert_eq!(ranked[0], ("Show.S01E02.HDTV-B".into(), true));
        assert!(ranked[1..].iter().all(|(_, suggested)| !suggested));
    }

    #[test]
    fn long_lists_are_cut_short() {
        let ranked = rank_for("Show.S01E02.BluRay.mkv", (0..50).map(|n| subtitle("Show.S01E02.BluRay", n)).collect());
        assert_eq!(ranked.len(), MAX_KEPT);
        assert_eq!(ranked.iter().filter(|(_, suggested)| *suggested).count(), MAX_SUGGESTED);
    }
}
