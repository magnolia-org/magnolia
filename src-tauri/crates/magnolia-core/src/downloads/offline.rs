//! what the page needs to show a downloaded title without the internet.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use tokio::sync::Mutex;

use super::Download;
use crate::net::{self, MEGABYTE};
use crate::storage::write_atomically;

const IMAGE_BASE_URL: &str = "https://image.tmdb.org/t/p";
const MAX_IMAGE_BYTES: usize = 8 * MEGABYTE;
const IMAGES_AT_ONCE: usize = 6;

const POSTER: &str = "w500";
const BACKDROP: &str = "w1280";
const LOGO: &str = "w500";
const STILL: &str = "w780";
const PHOTO: &str = "w185";

/// everything the page knows about a title, as tmdb describes it.
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct SavedTitle {
    details: Value,
    /// by season number
    #[serde(default)]
    seasons: HashMap<u32, Value>,
    /// the lettering of its name, null when there is none
    #[serde(default)]
    logo: Value,
    /// false for titles saved by older versions, which kept less
    #[serde(default)]
    complete: bool,
}

impl SavedTitle {
    fn describes(&self, download: &Download) -> bool {
        let is_known = |episode: &Value| episode["episode_number"] == download.episode;
        self.complete
            && (download.media_type == "movie" || list(&self.seasons, download.season).iter().any(is_known))
    }

    /// the pictures its page shows. episodes only show theirs offline once they are downloaded, and
    /// whoever downloads one of a season likely wants others of it.
    fn pictures(&self, downloads: &[Download]) -> HashSet<Picture> {
        let mut pictures = HashSet::new();
        let mut add = |size, path: &Value| pictures.extend(Picture::new(size, path));
        for media in downloads.iter().map(|download| &download.media).chain([&self.details]) {
            add(POSTER, &media["poster_path"]);
            add(BACKDROP, &media["backdrop_path"]);
        }
        add(LOGO, &self.logo["file_path"]);
        let credits = &self.details["credits"];
        let people = [&credits["cast"], &credits["crew"], &self.details["created_by"]];
        for person in people.into_iter().filter_map(Value::as_array).flatten() {
            add(PHOTO, &person["profile_path"]);
        }
        let seasons: HashSet<u32> = downloads.iter().map(|download| download.season).collect();
        for episode in seasons.into_iter().flat_map(|season| list(&self.seasons, season)) {
            add(STILL, &episode["still_path"]);
        }
        pictures
    }
}

fn list(seasons: &HashMap<u32, Value>, season: u32) -> &[Value] {
    seasons.get(&season).and_then(|season| season["episodes"].as_array()).map_or(&[], Vec::as_slice)
}

/// an image on tmdb.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Picture {
    /// one of tmdb's widths
    size: &'static str,
    /// such as "abc.jpg"
    name: String,
}

impl Picture {
    /// none for a path that isn't one of tmdb's, since it becomes part of a path on the disk.
    fn new(size: &'static str, path: &Value) -> Option<Self> {
        let name = path.as_str()?.strip_prefix('/')?;
        image_kind(name).map(|_| Self { size, name: name.to_string() })
    }

    async fn download_to(&self, folder: &Path) -> Result<(), String> {
        let url = format!("{IMAGE_BASE_URL}/{}/{}", self.size, self.name);
        let content = net::download(&url, MAX_IMAGE_BYTES).await?;
        write_atomically(&folder.join(&self.name), &content).map_err(|e| e.to_string())
    }
}

/// the mime type of an image by its name, none when it isn't a plain image name.
fn image_kind(name: &str) -> Option<&'static str> {
    let (stem, extension) = name.split_once('.')?;
    let is_plain = !stem.is_empty() && stem.bytes().all(|byte| byte.is_ascii_alphanumeric());
    match extension {
        _ if !is_plain => None,
        "jpg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

/// an image of a downloaded title.
pub struct SavedImage {
    pub mime_type: &'static str,
    pub content: Vec<u8>,
}

/// each title has a folder in `dir`, which also holds its videos.
pub(super) struct OfflineTitles {
    dir: PathBuf,
    /// taken to add or delete folders, so a title that is saved late doesn't bring one back
    folders: Mutex<()>,
    /// taken to download pictures, so none is downloaded twice
    downloading: Mutex<()>,
}

impl OfflineTitles {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, folders: Mutex::default(), downloading: Mutex::default() }
    }

    /// does nothing when the title's downloads are gone by now.
    pub async fn save(&self, folder: &str, title: SavedTitle, is_wanted: impl FnOnce() -> bool) -> io::Result<()> {
        let _guard = self.folders.lock().await;
        if !is_wanted() {
            return Ok(());
        }
        let folder = self.dir.join(folder);
        std::fs::create_dir_all(folder.join("artwork"))?;
        let title = SavedTitle { complete: true, ..title };
        write_atomically(&folder.join("title.json"), &serde_json::to_vec(&title)?)
    }

    /// whether all of the title's `downloads` can be shown offline.
    pub fn is_saved(&self, folder: &str, downloads: &[Download]) -> bool {
        self.title(folder).is_some_and(|title| downloads.iter().all(|download| title.describes(download)))
    }

    pub fn title(&self, folder: &str) -> Option<SavedTitle> {
        serde_json::from_slice(&std::fs::read(self.dir.join(folder).join("title.json")).ok()?).ok()
    }

    /// gets the pictures of a title that aren't there yet.
    pub async fn complete_pictures(&self, folder: &str, downloads: &[Download], may_continue: impl Fn() -> bool) {
        let _guard = self.downloading.lock().await;
        let Some(title) = self.title(folder) else { return };
        let folder = self.dir.join(folder).join("artwork");
        let missing = title.pictures(downloads).into_iter().filter(|picture| !folder.join(&picture.name).exists());
        let results: Vec<_> = futures_util::stream::iter(missing)
            .take_while(|_| std::future::ready(may_continue()))
            .map(|picture| {
                let folder = &folder;
                async move { picture.download_to(folder).await }
            })
            .buffer_unordered(IMAGES_AT_ONCE)
            .collect()
            .await;
        let errors: Vec<_> = results.iter().filter_map(|result| result.as_ref().err()).collect();
        if let Some(error) = errors.first() {
            log::warn!("{} images of a downloaded title are still missing: {error}", errors.len());
        }
    }

    /// `path` is the one it has on tmdb, such as "w500/abc.jpg". each is only kept in one size.
    pub fn image(&self, path: &str) -> Option<SavedImage> {
        let name = path.rsplit('/').next()?;
        let mime_type = image_kind(name)?;
        let mut titles = std::fs::read_dir(&self.dir).ok()?.flatten();
        let content = titles.find_map(|title| std::fs::read(title.path().join("artwork").join(name)).ok())?;
        Some(SavedImage { mime_type, content })
    }

    /// deletes everything about a title.
    pub async fn remove(&self, folder: &str) {
        let _guard = self.folders.lock().await;
        if let Err(e) = tokio::fs::remove_dir_all(self.dir.join(folder)).await {
            log::warn!("failed to delete the folder of a downloaded title: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::queue::tests::episode;
    use super::*;
    use serde_json::json;

    fn show() -> SavedTitle {
        SavedTitle {
            details: json!({
                "poster_path": "/poster.jpg",
                "backdrop_path": "/../../evil.jpg",
                "credits": { "cast": [{ "profile_path": "/actor.jpg" }, { "profile_path": null }] },
            }),
            seasons: HashMap::from([
                (1, json!({ "episodes": [{ "episode_number": 1, "still_path": "/one.jpg" }] })),
                (2, json!({ "episodes": [{ "episode_number": 1, "still_path": "/two.jpg" }] })),
            ]),
            logo: json!({ "file_path": "/logo.svg" }),
            complete: false,
        }
    }

    #[tokio::test]
    async fn a_title_is_kept_as_long_as_it_has_downloads() {
        let dir = tempfile::tempdir().unwrap();
        let titles = OfflineTitles::new(dir.path().to_path_buf());
        titles.save("9-tv", show(), || false).await.unwrap();
        assert!(titles.title("9-tv").is_none());

        titles.save("9-tv", show(), || true).await.unwrap();
        assert!(titles.is_saved("9-tv", &[episode(1)]));
        // one that aired since
        assert!(!titles.is_saved("9-tv", &[episode(1), episode(2)]));

        std::fs::write(dir.path().join("9-tv/artwork/abc.png"), "x").unwrap();
        let image = titles.image("/w300/abc.png").unwrap();
        assert_eq!((image.mime_type, image.content), ("image/png", b"x".to_vec()));
        assert!(titles.image("/w300/../title.json").is_none());

        titles.remove("9-tv").await;
        assert!(titles.title("9-tv").is_none() && titles.image("abc.png").is_none());
    }

    #[test]
    fn titles_of_older_versions_are_incomplete() {
        let old = json!({ "details": {}, "seasons": { "1": { "episodes": [{ "episode_number": 1 }] } } });
        let title: SavedTitle = serde_json::from_value(old).unwrap();
        assert!(!title.describes(&episode(1)));
    }

    #[test]
    fn pictures_are_those_the_page_shows() {
        let names: HashSet<_> = show().pictures(&[episode(1)]).into_iter().map(|picture| picture.name).collect();
        assert_eq!(names, HashSet::from(["poster.jpg", "actor.jpg", "one.jpg", "logo.svg"].map(String::from)));
    }

    #[test]
    fn image_names_stay_in_their_folder() {
        assert_eq!(image_kind("a1B2.jpg"), Some("image/jpeg"));
        for name in ["../a.jpg", "a/b.jpg", "a.exe", ".jpg", "a.b.jpg", "a", ""] {
            assert_eq!(image_kind(name), None, "{name}");
        }
    }
}
