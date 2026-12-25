//! subtitles the user imported for whole shows.

use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::files::parse_episode_number;
use crate::net::{self, MEGABYTE};
use crate::subtitles::{subtitle_extension, MAX_SUBTITLE_BYTES, SUBTITLE_EXTENSIONS};

/// how much one zip archive may unpack to.
const MAX_ARCHIVE_BYTES: usize = 512 * MEGABYTE;

#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportResult {
    pub imported: u32,
    /// files whose name says no episode
    pub skipped: u32,
    pub errors: Vec<String>,
}

/// subtitle files by show, stored as `<show id>/S01E002.<extension>`.
pub struct SubtitlePackStore {
    dir: PathBuf,
}

impl SubtitlePackStore {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("subtitle_packs") }
    }

    /// imports subtitle files, folders and zip archives, each file as the episode in its name.
    pub fn import(&self, show_id: i64, paths: &[String]) -> Result<ImportResult, String> {
        let show_dir = self.show_dir(show_id);
        fs::create_dir_all(&show_dir).map_err(|e| e.to_string())?;
        let mut import = Import { show_dir, result: ImportResult::default() };
        for path in paths.iter().map(Path::new) {
            let is_zip = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
            let imported = if !path.exists() {
                Err("not found".to_string())
            } else if is_zip && path.is_file() {
                import.add_archive(path)
            } else {
                import.add_path(path)
            };
            if let Err(e) = imported {
                import.result.errors.push(format!("{}: {e}", path.display()));
            }
        }
        Ok(import.result)
    }

    pub fn episode_file(&self, show_id: i64, season: u32, episode: u32) -> Option<PathBuf> {
        let dir = self.show_dir(show_id);
        let files = SUBTITLE_EXTENSIONS.iter().map(|extension| dir.join(file_name(season, episode, extension)));
        files.into_iter().find(|path| path.exists())
    }

    /// the episodes with subtitles, by season.
    pub fn coverage(&self, show_id: i64) -> HashMap<u32, Vec<u32>> {
        let mut coverage: HashMap<u32, Vec<u32>> = HashMap::new();
        let entries = fs::read_dir(self.show_dir(show_id)).into_iter().flatten().flatten();
        for (season, episode) in entries.filter_map(|entry| parse_episode_number(entry.file_name().to_str()?, 1)) {
            coverage.entry(season).or_default().push(episode);
        }
        for episodes in coverage.values_mut() {
            episodes.sort_unstable();
            episodes.dedup();
        }
        coverage
    }

    pub fn remove_episode(&self, show_id: i64, season: u32, episode: u32) -> Result<(), String> {
        while let Some(path) = self.episode_file(show_id, season, episode) {
            fs::remove_file(path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn clear(&self, show_id: i64) -> Result<(), String> {
        let dir = self.show_dir(show_id);
        if dir.exists() {
            fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn show_dir(&self, show_id: i64) -> PathBuf {
        self.dir.join(show_id.to_string())
    }
}

struct Import {
    show_dir: PathBuf,
    result: ImportResult,
}

impl Import {
    fn add_path(&mut self, path: &Path) -> Result<(), String> {
        if path.is_dir() {
            for entry in fs::read_dir(path).map_err(|e| e.to_string())?.flatten() {
                // a linked folder could lead back here
                if !entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
                    self.add_path(&entry.path())?;
                }
            }
            return Ok(());
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some(target) = self.target(&name) {
            self.record(&name, fs::copy(path, target).map(drop));
        }
        Ok(())
    }

    fn add_archive(&mut self, path: &Path) -> Result<(), String> {
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let mut unpacked = 0;
        for index in 0..archive.len() {
            let file = archive.by_index(index).map_err(|e| e.to_string())?;
            let path = file.name().map_err(|e| e.to_string())?.to_string();
            let name = path.rsplit(['/', '\\']).next().unwrap_or(&path);
            let Some(target) = self.target(name) else { continue };

            let saved = net::read_limited(file, MAX_SUBTITLE_BYTES).and_then(|content| {
                unpacked += content.len();
                fs::write(target, content)
            });
            self.record(name, saved);
            if unpacked > MAX_ARCHIVE_BYTES {
                return Err("the archive is too large".to_string());
            }
        }
        Ok(())
    }

    /// where a file belongs, none when it isn't a subtitle or names no episode.
    fn target(&mut self, name: &str) -> Option<PathBuf> {
        let extension = subtitle_extension(name)?;
        let Some((season, episode)) = episode_in_name(name) else {
            self.result.skipped += 1;
            return None;
        };
        Some(self.show_dir.join(file_name(season, episode, extension)))
    }

    fn record(&mut self, name: &str, saved: std::io::Result<()>) {
        match saved {
            Ok(()) => self.result.imported += 1,
            Err(e) => self.result.errors.push(format!("{name}: {e}")),
        }
    }
}

fn file_name(season: u32, episode: u32, extension: &str) -> String {
    format!("S{season:02}E{episode:03}.{extension}")
}

/// the season and episode in a file's name. fansubs often write nothing but the number.
fn episode_in_name(name: &str) -> Option<(u32, u32)> {
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    let number = NUMBER.get_or_init(|| Regex::new(r"(?:^|[-\[\s._])(\d{2,3})(?:[-\]\s._]|$)").unwrap());

    let stem = Path::new(name).file_stem()?.to_str()?;
    parse_episode_number(stem, 1).or_else(|| {
        let mut numbers = number.captures_iter(stem).filter_map(|found| found[1].parse().ok());
        numbers.find(|episode| (1..500).contains(episode)).map(|episode| (1, episode))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn episodes_are_read_from_names() {
        assert_eq!(episode_in_name("Show.S02E05.srt"), Some((2, 5)));
        assert_eq!(episode_in_name("Show 1x07.ass"), Some((1, 7)));
        assert_eq!(episode_in_name("Show Episode 12.srt"), Some((1, 12)));
        assert_eq!(episode_in_name("Show_E03.srt"), Some((1, 3)));
        assert_eq!(episode_in_name("[Group] Show - 08 [1080p].ass"), Some((1, 8)));
        assert_eq!(episode_in_name("Show_09.ass"), Some((1, 9)));
        assert_eq!(episode_in_name("10.srt"), Some((1, 10)));
        assert_eq!(episode_in_name("Credits.srt"), None);
    }

    #[test]
    fn imported_files_and_archives_are_found_again() {
        let dir = tempfile::tempdir().unwrap();
        let subtitle = dir.path().join("Show.S01E02.srt");
        fs::write(&subtitle, "hi").unwrap();
        let archive = dir.path().join("pack.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        for name in ["pack/Show.S01E03.ass", "../../Show.S02E01.srt", "pack/readme.txt", "pack/Credits.srt"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"hi").unwrap();
        }
        zip.finish().unwrap();
        let store = SubtitlePackStore::new(dir.path());

        let paths = [subtitle, archive].map(|path| path.to_string_lossy().into_owned());
        let result = store.import(7, &paths).unwrap();
        assert_eq!((result.imported, result.skipped, result.errors.len()), (3, 1, 0));
        assert_eq!(store.coverage(7), HashMap::from([(1, vec![2, 3]), (2, vec![1])]));
        assert!(store.episode_file(7, 2, 1).unwrap().starts_with(dir.path().join("subtitle_packs/7")));

        store.remove_episode(7, 1, 2).unwrap();
        assert!(store.episode_file(7, 1, 2).is_none());
        store.clear(7).unwrap();
        assert!(store.coverage(7).is_empty());
    }
}
