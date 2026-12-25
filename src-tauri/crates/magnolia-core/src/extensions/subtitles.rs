//! finding subtitles with a subtitle extension.

use serde::Deserialize;

use super::{engine, LoadedExtension};
use crate::subtitles::{Subtitle, SubtitleRequest};

#[derive(Debug, Deserialize)]
struct ScriptSubtitle {
    url: String,
    language: Option<String>,
    /// a language code
    lang: Option<String>,
    release_name: Option<String>,
    is_hearing_impaired: Option<bool>,
    is_forced: Option<bool>,
    is_machine_translated: Option<bool>,
    is_trusted: Option<bool>,
    video_source: Option<String>,
    downloads: Option<i64>,
    rating: Option<f64>,
    votes: Option<i64>,
    encoding: Option<String>,
}

/// blocks until the source answered.
pub fn fetch(extension: &LoadedExtension, request: &SubtitleRequest) -> Result<Vec<Subtitle>, String> {
    let manifest = &extension.manifest;
    let source = manifest.subtitle_source_name.as_ref().unwrap_or(&manifest.name);
    let subtitles: Vec<ScriptSubtitle> = engine::call_for_list(extension, "fetch_subtitles", request)?;
    let complete = |subtitle: ScriptSubtitle| {
        let lang = subtitle.lang.or_else(|| subtitle.language.clone()).unwrap_or_default();
        Subtitle {
            language: subtitle.language.unwrap_or_else(|| lang.clone()),
            lang,
            url: subtitle.url,
            source: source.clone(),
            is_hearing_impaired: subtitle.is_hearing_impaired.unwrap_or(false),
            is_forced: subtitle.is_forced.unwrap_or(false),
            is_machine_translated: subtitle.is_machine_translated.unwrap_or(false),
            is_trusted: subtitle.is_trusted.unwrap_or(false),
            release_name: subtitle.release_name,
            video_source: subtitle.video_source,
            downloads: subtitle.downloads.and_then(|count| count.try_into().ok()).unwrap_or(0),
            rating: subtitle.rating,
            votes: subtitle.votes.and_then(|count| count.try_into().ok()),
            encoding: subtitle.encoding,
        }
    };
    Ok(subtitles.into_iter().filter(|subtitle| !subtitle.url.is_empty()).map(complete).collect())
}
