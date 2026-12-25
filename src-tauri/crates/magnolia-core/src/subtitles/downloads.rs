use encoding_rs::{Encoding, UTF_8};
use std::borrow::Cow;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::{ads, cues, subtitle_extension, MAX_SUBTITLE_BYTES};
use crate::net;

/// downloaded and cleaned subtitles, kept as files for the player until the app starts again.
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

    /// downloads a subtitle file, or the first one inside a zip, and returns its path. `encoding`
    /// is what the site says the text is written in.
    pub async fn download(&self, url: &str, encoding: Option<&str>) -> Result<String, String> {
        let content = net::download(url, MAX_SUBTITLE_BYTES).await.map_err(|e| format!("download failed: {e}"))?;
        let (content, extension) = if content.starts_with(b"PK") {
            first_subtitle_in_zip(content)?
        } else {
            let path = url.split(['?', '#']).next().unwrap_or(url);
            (content, subtitle_extension(path).unwrap_or("srt"))
        };
        let path = self.dir.join(format!("subtitle_{}.{extension}", self.next_number()));
        std::fs::write(&path, to_utf8(&content, encoding)).map_err(|e| format!("failed to save the subtitle: {e}"))?;
        Ok(path.to_string_lossy().into_owned())
    }

    /// a copy of a subtitle file without its ads, which can be changed later. formats that can't be
    /// read stay where they are.
    pub fn copy_for_player(&self, path: &Path) -> PathBuf {
        self.clean_copy(path).unwrap_or_else(|| path.to_path_buf())
    }

    /// whether a file is a copy of ours, and not the user's own.
    pub fn owns(&self, path: &Path) -> bool {
        path.starts_with(&self.dir)
    }

    fn clean_copy(&self, path: &Path) -> Option<PathBuf> {
        let name = path.file_name()?;
        let extension = subtitle_extension(name.to_str()?)?;
        if std::fs::metadata(path).ok()?.len() > MAX_SUBTITLE_BYTES as u64 {
            return None;
        }
        let content = std::fs::read(path).ok()?;
        let content = to_utf8(&content, None);
        cues::read(&content, extension)?;
        let content = match ads::remove(&content, extension) {
            Some((cleaned, removed)) => {
                log::info!("removed {removed} ads from the subtitles");
                cleaned
            }
            None => content.into_owned(),
        };
        // the name stays, since it is how the page knows the file
        let dir = self.dir.join(self.next_number().to_string());
        let copy = dir.join(name);
        let saved = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&copy, content));
        saved.inspect_err(|e| log::warn!("failed to copy the subtitles: {e}")).ok()?;
        Some(copy)
    }

    fn next_number(&self) -> u32 {
        self.count.fetch_add(1, Ordering::Relaxed)
    }
}

/// sites are often wrong about utf-8, and text in no known encoding is left to the player's guess.
fn to_utf8<'a>(content: &'a [u8], encoding: Option<&str>) -> Cow<'a, [u8]> {
    let marked = Encoding::for_bom(content).map(|(encoding, _)| encoding);
    if marked.is_none() && std::str::from_utf8(content).is_ok() {
        return content.into();
    }
    let named = encoding.and_then(|name| Encoding::for_label(name.trim().as_bytes())).filter(|named| *named != UTF_8);
    match marked.or(named) {
        Some(encoding) if encoding != UTF_8 => encoding.decode(content).0.into_owned().into_bytes().into(),
        _ => content.into(),
    }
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
    fn text_becomes_utf8() {
        let greek = b"\xc5\xec\xf6\xe1\xed\xdf\xe6\xef\xed\xf4\xe1\xe9";
        assert_eq!(*to_utf8(greek, Some("CP1253")), *"Εμφανίζονται".as_bytes());
        assert_eq!(*to_utf8("é".as_bytes(), Some("CP1252")), *"é".as_bytes());
        assert_eq!(*to_utf8(b"\xff\xfeh\0i\0", None), *b"hi");
        assert_eq!(*to_utf8(greek, Some("UTF-8")), *greek);
        assert_eq!(*to_utf8(greek, None), *greek);
    }

    #[test]
    fn the_player_gets_a_copy_without_ads() {
        let dir = tempfile::tempdir().unwrap();
        let downloads = SubtitleDownloads::new(dir.path()).unwrap();
        let path = dir.path().join("Movie.srt");
        let line = "1\n00:00:01,000 --> 00:00:02,000\nHello.\n\n";
        std::fs::write(&path, line).unwrap();
        let copy = downloads.copy_for_player(&path);
        assert!(downloads.owns(&copy) && !downloads.owns(&path));
        assert_eq!(std::fs::read_to_string(copy).unwrap(), line);
        let unreadable = dir.path().join("Movie.sub");
        std::fs::write(&unreadable, "").unwrap();
        assert_eq!(downloads.copy_for_player(&unreadable), unreadable);

        let with_ad = format!("{line}2\n00:00:03,000 --> 00:00:04,000\nwww.OpenSubtitles.org\n");
        std::fs::write(&path, &with_ad).unwrap();
        let cleaned = downloads.copy_for_player(&path);
        assert_ne!(cleaned, path);
        assert_eq!(cleaned.file_name(), path.file_name());
        assert_eq!(std::fs::read_to_string(cleaned).unwrap(), line);
        assert_eq!(std::fs::read_to_string(path).unwrap(), with_ad);
    }
}
