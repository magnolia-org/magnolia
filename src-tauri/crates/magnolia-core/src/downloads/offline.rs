//! what the page needs to show a downloaded title without the internet.

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::net::{self, MEGABYTE};
use crate::storage::write_atomically;

const IMAGE_BASE_URL: &str = "https://image.tmdb.org/t/p";
const MAX_IMAGE_BYTES: usize = 8 * MEGABYTE;

/// a picture on tmdb.
#[derive(Debug, Clone, Deserialize)]
pub struct Artwork {
    /// one of tmdb's widths, such as "w500"
    pub size: String,
    /// such as "/abc.jpg"
    pub path: String,
}

impl Artwork {
    /// the page sends these, and they become part of a path.
    fn is_valid(&self) -> bool {
        let is_plain = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric());
        is_plain(&self.size) && self.path.strip_prefix('/').is_some_and(is_image_name)
    }
}

fn is_image_name(name: &str) -> bool {
    let is_name = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric());
    name.split_once('.').is_some_and(|(stem, extension)| is_name(stem) && matches!(extension, "jpg" | "png"))
}

#[derive(Default, Serialize, Deserialize)]
struct SavedTitle {
    details: Value,
    /// by season number
    seasons: HashMap<u32, Value>,
}

/// each title has a folder in `dir`, which also holds its videos.
pub(super) struct OfflineTitles {
    dir: PathBuf,
}

impl OfflineTitles {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// adds to the seasons that are saved already. the pictures arrive later.
    pub fn save(&self, folder: &str, details: Value, seasons: HashMap<u32, Value>, artwork: Vec<Artwork>) {
        let mut title = self.read(folder).unwrap_or_default();
        title.details = details;
        title.seasons.extend(seasons);
        let folder = self.dir.join(folder);
        let saved = std::fs::create_dir_all(folder.join("artwork"))
            .and_then(|()| write_atomically(&folder.join("title.json"), &serde_json::to_vec(&title)?));
        if let Err(e) = saved {
            log::warn!("failed to save the details of a downloaded title: {e}");
            return;
        }
        tokio::spawn(async move {
            for image in artwork.iter().filter(|image| image.is_valid()) {
                let path = folder.join("artwork").join(&image.path[1..]);
                if path.exists() {
                    continue;
                }
                let url = format!("{IMAGE_BASE_URL}/{}{}", image.size, image.path);
                let saved = match net::download(&url, MAX_IMAGE_BYTES).await {
                    Ok(content) => write_atomically(&path, &content).map_err(|e| e.to_string()),
                    Err(e) => Err(e),
                };
                if let Err(e) = saved {
                    log::warn!("failed to save an image of a downloaded title: {e}");
                }
            }
        });
    }

    pub fn title(&self, folder: &str) -> Option<Value> {
        serde_json::to_value(self.read(folder)?).ok()
    }

    /// `name` is the last part of its address, which says nothing about its title.
    pub fn artwork(&self, name: &str) -> Option<String> {
        if !is_image_name(name) {
            return None;
        }
        let titles = std::fs::read_dir(&self.dir).ok()?;
        let content = titles.flatten().find_map(|title| std::fs::read(title.path().join("artwork").join(name)).ok())?;
        let kind = if name.ends_with(".png") { "png" } else { "jpeg" };
        Some(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(content)))
    }

    /// deletes everything about a title.
    pub async fn remove(&self, folder: &str) {
        if let Err(e) = tokio::fs::remove_dir_all(self.dir.join(folder)).await {
            log::warn!("failed to delete the folder of a downloaded title: {e}");
        }
    }

    fn read(&self, folder: &str) -> Option<SavedTitle> {
        serde_json::from_slice(&std::fs::read(self.dir.join(folder).join("title.json")).ok()?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn seasons_add_up_and_images_are_found() {
        let dir = tempfile::tempdir().unwrap();
        let titles = OfflineTitles::new(dir.path().to_path_buf());
        titles.save("9-tv", json!({ "name": "Old" }), HashMap::from([(1, json!("one"))]), vec![]);
        titles.save("9-tv", json!({ "name": "New" }), HashMap::from([(2, json!("two"))]), vec![]);
        let expected = json!({ "details": { "name": "New" }, "seasons": { "1": "one", "2": "two" } });
        assert_eq!(titles.title("9-tv"), Some(expected));
        assert_eq!(titles.title("8-tv"), None);

        std::fs::write(dir.path().join("9-tv/artwork/abc.png"), "x").unwrap();
        assert_eq!(titles.artwork("abc.png").as_deref(), Some("data:image/png;base64,eA=="));
        assert_eq!(titles.artwork("../title.json"), None);
    }

    #[test]
    fn artwork_paths_stay_in_their_folder() {
        let is_valid = |size: &str, path: &str| Artwork { size: size.to_string(), path: path.to_string() }.is_valid();
        assert!(is_valid("w500", "/a1B2.jpg"));
        for path in ["/../a.jpg", "a.jpg", "/a/b.jpg", "/a.exe", "/.jpg", "//a.jpg"] {
            assert!(!is_valid("w500", path), "{path}");
        }
        assert!(!is_valid("../w500", "/a.jpg"));
    }
}
