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
            release_name: subtitle.release_name,
        }
    };
    Ok(subtitles.into_iter().filter(|subtitle| !subtitle.url.is_empty()).map(complete).collect())
}
