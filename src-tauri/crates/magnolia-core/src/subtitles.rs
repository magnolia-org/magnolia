//! subtitles from the internet. extensions find them, and they are downloaded here.

use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::net::{self, MEGABYTE};

pub(crate) const MAX_SUBTITLE_BYTES: usize = 16 * MEGABYTE;
pub(crate) const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub"];

/// the movie or episode to find subtitles for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleRequest {
    pub tmdb_id: String,
    pub imdb_id: Option<String>,
    /// "movie" or "tv"
    pub media_type: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Subtitle {
    pub url: String,
    /// a name or a code, depending on the source
    pub language: String,
    pub lang: String,
    /// the name the extension gives its source
    pub source: String,
    pub is_hearing_impaired: bool,
    pub release_name: Option<String>,
}

/// downloaded subtitles, kept as files for the player until the app starts again.
pub struct SubtitleDownloads {
    dir: PathBuf,
    count: AtomicU32,
}

impl SubtitleDownloads {
    pub fn new(data_dir: &Path) -> std::io::Result<Self> {
        let dir = data_dir.join("subtitle_downloads");
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::create_dir_all(&dir)?;
        Ok(Self { dir, count: AtomicU32::new(0) })
    }

    /// downloads a subtitle file, or the first one inside a zip, and returns its path.
    pub async fn download(&self, url: &str) -> Result<String, String> {
        let content = net::download(url, MAX_SUBTITLE_BYTES).await.map_err(|e| format!("download failed: {e}"))?;
        let (content, extension) = if content.starts_with(b"PK") {
            first_subtitle_in_zip(content)?
        } else {
            let path = url.split(['?', '#']).next().unwrap_or(url);
            (content, subtitle_extension(path).unwrap_or("srt"))
        };
        let number = self.count.fetch_add(1, Ordering::Relaxed);
        let path = self.dir.join(format!("subtitle_{number}.{extension}"));
        std::fs::write(&path, content).map_err(|e| format!("failed to save the subtitle: {e}"))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

/// which kind of subtitle file a name belongs to, none when it isn't one.
pub(crate) fn subtitle_extension(name: &str) -> Option<&'static str> {
    let extension = Path::new(name).extension()?;
    SUBTITLE_EXTENSIONS.iter().find(|known| extension.eq_ignore_ascii_case(known)).copied()
}

fn first_subtitle_in_zip(content: Vec<u8>) -> Result<(Vec<u8>, &'static str), String> {
    let broken = |e: &dyn std::fmt::Display| format!("the zip archive can't be read: {e}");
    let mut archive = zip::ZipArchive::new(Cursor::new(content)).map_err(|e| broken(&e))?;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|e| broken(&e))?;
        let extension = subtitle_extension(&file.name().map_err(|e| broken(&e))?);
        if let Some(extension) = extension {
            return Ok((net::read_limited(file, MAX_SUBTITLE_BYTES).map_err(|e| broken(&e))?, extension));
        }
    }
    Err("the zip archive holds no subtitles".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_are_known_by_their_extension() {
        assert_eq!(subtitle_extension("Show.S01E01.SRT"), Some("srt"));
        assert_eq!(subtitle_extension("https://example.com/a.ass"), Some("ass"));
        assert_eq!(subtitle_extension("readme.txt"), None);
        assert_eq!(subtitle_extension("srt"), None);
    }
}
