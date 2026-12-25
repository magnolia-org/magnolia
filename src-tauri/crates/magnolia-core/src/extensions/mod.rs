//! extensions: single `.rhai` scripts that add trackers, subtitle sources and debrid services.
//!
//! a script describes itself in `manifest()` and does its work in `search(ctx)`,
//! `fetch_subtitles(ctx)`, or `list_files(ctx)` and `resolve(ctx)`. `host_api` lists the
//! functions it can call.

pub mod debrid;
mod engine;
mod host_api;
mod http;
pub mod manifest;
mod subtitles;
pub mod tracker;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

use crate::files::MediaFile;
use crate::net::{self, MEGABYTE};
use crate::storage::{write_atomically, JsonFile};
use crate::subtitles::{Subtitle, SubtitleRequest};
pub use debrid::{DebridFile, DebridTorrent};
use manifest::{ExtensionManifest, ExtensionType};

/// these can be turned off but not removed, and are updated together with the app.
const PREINSTALLED: &[(&str, &str)] = &[
    ("nyaa", include_str!("../../extensions/nyaa.rhai")),
    ("limetorrents", include_str!("../../extensions/limetorrents.rhai")),
    ("thepiratebay", include_str!("../../extensions/thepiratebay.rhai")),
    ("eztv", include_str!("../../extensions/eztv.rhai")),
    ("opensubtitles", include_str!("../../extensions/opensubtitles.rhai")),
    ("gestdown", include_str!("../../extensions/gestdown.rhai")),
    ("torbox", include_str!("../../extensions/torbox.rhai")),
];
const PREINSTALLED_ORIGIN: &str = "preinstalled";
const MAX_SCRIPT_BYTES: usize = MEGABYTE;

/// what is remembered about an installed extension.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Installation {
    id: String,
    /// "preinstalled", "file:<path>" or "url:<url>"
    origin: String,
    enabled: bool,
    /// the user's settings, which can hold api keys
    #[serde(default)]
    field_values: HashMap<String, String>,
}

impl Installation {
    fn new(id: &str, origin: String) -> Self {
        Self { id: id.to_string(), origin, enabled: true, field_values: HashMap::new() }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedExtensions {
    #[serde(default)]
    extensions: Vec<Installation>,
}

#[derive(Clone)]
struct Script {
    manifest: ExtensionManifest,
    source: String,
}

#[derive(Clone)]
pub struct LoadedExtension {
    pub id: String,
    pub manifest: ExtensionManifest,
    pub field_values: HashMap<String, String>,
    pub source: String,
}

/// an extension as the settings show it.
#[derive(Serialize)]
pub struct ExtensionInfo {
    pub id: String,
    pub origin: String,
    pub enabled: bool,
    pub manifest: ExtensionManifest,
    pub field_values: HashMap<String, String>,
}

pub struct ExtensionManager {
    /// holds the scripts, by id
    dir: PathBuf,
    saved: JsonFile<SavedExtensions>,
    scripts: RwLock<HashMap<String, Script>>,
}

impl ExtensionManager {
    pub fn new(data_dir: &Path) -> std::io::Result<Self> {
        let dir = data_dir.join("extensions");
        std::fs::create_dir_all(&dir)?;
        let saved = JsonFile::<SavedExtensions>::open(dir.join("extensions.json"));

        saved.update(|saved| {
            for (id, _) in PREINSTALLED {
                match saved.extensions.iter_mut().find(|installed| installed.id == *id) {
                    Some(installed) => installed.origin = PREINSTALLED_ORIGIN.to_string(),
                    None => saved.extensions.push(Installation::new(id, PREINSTALLED_ORIGIN.to_string())),
                }
            }
        });
        let ids: Vec<String> = saved.read(|saved| saved.extensions.iter().map(|installed| installed.id.clone()).collect());
        let scripts = ids
            .into_iter()
            .filter_map(|id| {
                let script = load_script(&dir, &id).inspect_err(|e| log::error!("extension {id}: {e}")).ok()?;
                Some((id, script))
            })
            .collect();
        Ok(Self { dir, saved, scripts: RwLock::new(scripts) })
    }

    pub fn list(&self) -> Vec<ExtensionInfo> {
        self.select(|_, _| true)
            .into_iter()
            .map(|(installed, script)| ExtensionInfo {
                id: installed.id,
                origin: installed.origin,
                enabled: installed.enabled,
                field_values: installed.field_values,
                manifest: script.manifest,
            })
            .collect()
    }

    /// the extensions of one type that are turned on.
    pub fn enabled(&self, ext_type: ExtensionType) -> Vec<LoadedExtension> {
        self.select(|installed, script| installed.enabled && script.manifest.ext_type == ext_type)
            .into_iter()
            .map(|(installed, script)| LoadedExtension {
                id: installed.id,
                field_values: installed.field_values,
                manifest: script.manifest,
                source: script.source,
            })
            .collect()
    }

    pub fn enabled_debrid(&self, id: &str) -> Option<LoadedExtension> {
        self.enabled(ExtensionType::Debrid).into_iter().find(|extension| extension.id == id)
    }

    fn select(&self, matches: impl Fn(&Installation, &Script) -> bool) -> Vec<(Installation, Script)> {
        let scripts = self.scripts.read().unwrap_or_else(PoisonError::into_inner);
        self.saved.read(|saved| {
            let with_script = saved.extensions.iter().filter_map(|installed| Some((installed, scripts.get(&installed.id)?)));
            with_script
                .filter(|(installed, script)| matches(installed, script))
                .map(|(installed, script)| (installed.clone(), script.clone()))
                .collect()
        })
    }

    pub async fn install_from_path(&self, path: &str) -> Result<(), String> {
        let file = std::fs::File::open(path).map_err(|e| format!("failed to open {path}: {e}"))?;
        let script = net::read_limited(file, MAX_SCRIPT_BYTES).map_err(|e| format!("failed to read {path}: {e}"))?;
        self.install(script, format!("file:{path}")).await
    }

    pub async fn install_from_url(&self, url: &str) -> Result<(), String> {
        if !is_private_connection(url) {
            return Err("Extensions can only be installed from https links".to_string());
        }
        let script = net::download(url, MAX_SCRIPT_BYTES).await.map_err(|e| format!("download failed: {e}"))?;
        self.install(script, format!("url:{url}")).await
    }

    /// adds an extension, or updates the one with the same name.
    async fn install(&self, script: Vec<u8>, origin: String) -> Result<(), String> {
        let source = String::from_utf8(script).map_err(|_| "the script isn't a text file")?;
        let script = run_blocking(move || {
            let manifest = engine::read_manifest(&source)?;
            Ok(Script { manifest, source })
        })
        .await?;

        let id = slugify(&script.manifest.name);
        if PREINSTALLED.iter().any(|(preinstalled, _)| *preinstalled == id) {
            return Err(format!("{} is already part of Magnolia and can't be replaced", script.manifest.name));
        }
        write_atomically(&script_path(&self.dir, &id), script.source.as_bytes())
            .map_err(|e| format!("failed to save the extension: {e}"))?;

        self.scripts.write().unwrap_or_else(PoisonError::into_inner).insert(id.clone(), script);
        self.saved.update(|saved| match saved.extensions.iter_mut().find(|installed| installed.id == id) {
            Some(installed) => {
                installed.origin = origin;
                installed.enabled = true;
            }
            None => saved.extensions.push(Installation::new(&id, origin)),
        });
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        if PREINSTALLED.iter().any(|(preinstalled, _)| *preinstalled == id) {
            return Err("Preinstalled extensions can't be removed, only turned off".to_string());
        }
        // also makes sure that `id` is a file name magnolia gave out
        self.change(id, |_| {})?;
        self.saved.update(|saved| saved.extensions.retain(|installed| installed.id != id));
        self.scripts.write().unwrap_or_else(PoisonError::into_inner).remove(id);
        std::fs::remove_file(script_path(&self.dir, id)).map_err(|e| format!("failed to delete the script: {e}"))
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), String> {
        self.change(id, |installed| installed.enabled = enabled)
    }

    pub fn set_field_values(&self, id: &str, values: HashMap<String, String>) -> Result<(), String> {
        self.change(id, |installed| installed.field_values = values)
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut Installation)) -> Result<(), String> {
        self.saved.update(|saved| {
            let installed = saved.extensions.iter_mut().find(|installed| installed.id == id);
            change(installed.ok_or_else(|| format!("the extension '{id}' isn't installed"))?);
            Ok(())
        })
    }

    /// asks every subtitle extension at once. `automatic` picks the ones that may run without
    /// being asked, otherwise only the others run.
    pub async fn fetch_subtitles(&self, request: SubtitleRequest, automatic: bool) -> Vec<Subtitle> {
        let mut sources = self.enabled(ExtensionType::Subtitles);
        sources.retain(|source| source.manifest.can_auto_fetch.unwrap_or(false) == automatic);

        let fetches = sources.into_iter().map(|source| {
            let request = request.clone();
            async move {
                let id = source.id.clone();
                run_blocking(move || subtitles::fetch(&source, &request))
                    .await
                    .inspect_err(|e| log::warn!("subtitle extension {id}: {e}"))
                    .unwrap_or_default()
            }
        });
        futures_util::future::join_all(fetches).await.concat()
    }

    pub async fn list_debrid_files(&self, id: &str, torrent: DebridTorrent) -> Result<Vec<MediaFile>, String> {
        let extension = self.require_debrid(id)?;
        run_blocking(move || debrid::list_files(&extension, &torrent)).await
    }

    pub async fn resolve_debrid_stream(&self, id: &str, file: DebridFile) -> Result<String, String> {
        let extension = self.require_debrid(id)?;
        run_blocking(move || debrid::resolve(&extension, &file)).await
    }

    fn require_debrid(&self, id: &str) -> Result<LoadedExtension, String> {
        self.enabled_debrid(id).ok_or_else(|| format!("the streaming client '{id}' isn't available"))
    }
}

/// scripts block while they wait for a site, which the async runtime can't have.
pub(crate) async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work).await.map_err(|e| format!("the extension crashed: {e}"))?
}

fn load_script(dir: &Path, id: &str) -> Result<Script, String> {
    let source = match PREINSTALLED.iter().find(|(preinstalled, _)| *preinstalled == id) {
        Some((_, source)) => source.to_string(),
        None => std::fs::read_to_string(script_path(dir, id)).map_err(|e| format!("failed to read the script: {e}"))?,
    };
    Ok(Script { manifest: engine::read_manifest(&source)?, source })
}

fn script_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.rhai"))
}

/// whether nobody on the way could swap the script for their own.
fn is_private_connection(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url) else { return false };
    match url.scheme() {
        "https" => true,
        "http" => matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")),
        _ => false,
    }
}

fn slugify(name: &str) -> String {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).collect();
    if words.is_empty() {
        "extension".to_string()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::tracker::TrackerSearch;
    use super::*;
    use crate::search::{PassKind, SearchResult};

    const SCRIPT: &str = r#"
        fn manifest() { #{ name: "My Tracker", type: "tracker", tracker_name: "Mine", is_anime: false } }
        fn search(ctx) { [#{ title: "Show S01E02 1080p", info_hash: "0123456789abcdef0123456789abcdef01234567" }] }
    "#;

    fn extension(source: &str) -> LoadedExtension {
        let manifest = engine::read_manifest(source).unwrap();
        LoadedExtension {
            id: slugify(&manifest.name),
            manifest,
            field_values: HashMap::new(),
            source: source.to_string(),
        }
    }

    fn preinstalled(id: &str) -> LoadedExtension {
        extension(PREINSTALLED.iter().find(|(other, _)| *other == id).unwrap().1)
    }

    fn show_search(query: &str, imdb_id: Option<&str>) -> TrackerSearch {
        TrackerSearch {
            query: query.to_string(),
            kind: PassKind::Show,
            title: query.to_string(),
            anime: None,
            year: None,
            media_type: None,
            imdb_id: imdb_id.map(String::from),
            season: None,
            episode: None,
        }
    }

    fn search(id: &str, query: &str, imdb_id: Option<&str>) -> Vec<SearchResult> {
        tracker::search(&preinstalled(id), &show_search(query, imdb_id)).unwrap()
    }

    #[test]
    fn preinstalled_extensions_are_valid() {
        for (id, source) in PREINSTALLED {
            assert_eq!(extension(source).id, *id);
        }
    }

    #[tokio::test]
    async fn installed_extensions_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("mine.rhai");
        std::fs::write(&script, SCRIPT).unwrap();
        let manager = ExtensionManager::new(dir.path()).unwrap();
        manager.install_from_path(script.to_str().unwrap()).await.unwrap();
        manager.set_field_values("my-tracker", HashMap::from([("key".into(), "secret".into())])).unwrap();
        manager.set_enabled("nyaa", false).unwrap();

        let manager = ExtensionManager::new(dir.path()).unwrap();
        let trackers = manager.enabled(ExtensionType::Tracker);
        let mine = trackers.iter().find(|tracker| tracker.id == "my-tracker").unwrap();
        assert_eq!(mine.field_values["key"], "secret");
        assert!(!trackers.iter().any(|tracker| tracker.id == "nyaa"));
        assert_eq!(tracker::search(mine, &show_search("show", None)).unwrap()[0].release.episode, Some(2));

        manager.remove("my-tracker").unwrap();
        assert!(manager.remove("nyaa").is_err());
        assert!(manager.remove("../extensions").is_err());
        assert_eq!(manager.list().len(), PREINSTALLED.len());
    }

    #[test]
    fn broken_manifests_are_refused() {
        let error = |body: &str| engine::read_manifest(&format!("fn manifest() {{ #{{ {body} }} }}")).unwrap_err();
        assert!(error(r#"name: "a", type: "virus""#).contains("virus"));
        assert!(error(r#"name: "a", type: "tracker", is_anime: true"#).contains("tracker_name"));
        assert!(error(r#"name: "", type: "debrid", debrid_name: "b""#).contains("name"));
    }

    #[test]
    fn scripts_that_never_end_are_stopped() {
        assert!(engine::read_manifest("fn manifest() { loop {} }").is_err());
    }

    #[test]
    fn installing_needs_a_private_connection() {
        assert!(is_private_connection("https://example.com/a.rhai"));
        assert!(is_private_connection("http://localhost:8000/a.rhai"));
        assert!(!is_private_connection("http://example.com/a.rhai"));
        assert!(!is_private_connection("file:///a.rhai"));
    }

    // these ask the real sites: cargo test -p magnolia-core -- --ignored
    #[test]
    #[ignore]
    fn live_nyaa_search() {
        let results = search("nyaa", "one piece", None);
        assert!(!results.is_empty());
        for result in &results {
            let url = result.torrent_url.as_deref().unwrap();
            assert!(url.starts_with("https://nyaa.si/download/") && url.ends_with(".torrent"));
        }
        let unique: std::collections::HashSet<_> = results.iter().map(|result| &result.magnet_link).collect();
        assert_eq!(unique.len(), results.len());
    }

    #[test]
    #[ignore]
    fn live_piratebay_search() {
        assert!(!search("thepiratebay", "breaking bad", Some("tt0903747")).is_empty());
    }

    #[test]
    #[ignore]
    fn live_eztv_search() {
        assert!(!search("eztv", "breaking bad", Some("tt0903747")).is_empty());
    }

    // its domains change often, so only errors count here
    #[test]
    #[ignore]
    fn live_limetorrents_search() {
        search("limetorrents", "breaking bad", None);
    }

    #[test]
    #[ignore]
    fn live_opensubtitles_search() {
        let request = SubtitleRequest {
            imdb_id: Some("tt0903747".to_string()),
            media_type: "tv".to_string(),
            season: Some(1),
            episode: Some(2),
            episode_imdb_id: Some("tt1054724".to_string()),
            languages: vec!["en".to_string(), "pt-BR".to_string()],
            ..Default::default()
        };
        let find = |request: &SubtitleRequest| subtitles::fetch(&preinstalled("opensubtitles"), request).unwrap();
        let found = find(&request);
        for lang in ["en", "pt-BR"] {
            assert!(found.iter().any(|subtitle| subtitle.lang == lang && subtitle.downloads > 0), "{lang}");
        }
        assert!(found.iter().any(|subtitle| subtitle.video_source.as_deref() == Some("BluRay")));
        // the ids of episodes are sometimes missing or wrong
        assert!(!find(&SubtitleRequest { episode_imdb_id: Some("tt9999999".to_string()), ..request }).is_empty());
    }

    #[test]
    #[ignore]
    fn live_gestdown_search() {
        let request = SubtitleRequest {
            tvdb_id: Some(371980),
            media_type: "tv".to_string(),
            season: Some(1),
            episode: Some(2),
            languages: vec!["en".to_string(), "xx".to_string(), "fr".to_string()],
            release_names: vec!["Severance.S01E02.1080p.WEB.H264-CAKES.mkv".to_string()],
            ..Default::default()
        };
        let found = subtitles::fetch(&preinstalled("gestdown"), &request).unwrap();
        assert!(found.iter().any(|subtitle| subtitle.lang == "fr"));
        let ranked = crate::subtitles::rank(found, &request);
        let best = ranked[0].subtitle.release_name.as_ref().unwrap();
        assert!(ranked[0].is_suggested && best.contains("S01E02") && best.contains("CAKES"), "{best}");
        let unknown = SubtitleRequest { tvdb_id: Some(999_999_999), ..request };
        assert!(subtitles::fetch(&preinstalled("gestdown"), &unknown).unwrap().is_empty());
    }

    #[test]
    #[ignore]
    fn live_subtitles_fit_the_video() {
        for (name, source) in [
            ("Dune.Part.Two.2024.1080p.BluRay.x264-ROEN.mkv", "BluRay"),
            ("Dune.Part.Two.2024.2160p.AMZN.WEB-DL.H.265-FLUX.mkv", "WEB-DL"),
        ] {
            let request = SubtitleRequest {
                imdb_id: Some("tt15239678".to_string()),
                media_type: "movie".to_string(),
                release_names: vec![name.to_string()],
                ..Default::default()
            };
            let found = subtitles::fetch(&preinstalled("opensubtitles"), &request).unwrap();
            assert!(found.iter().any(|subtitle| subtitle.rating.is_some() && subtitle.votes > Some(0)));
            let ranked = crate::subtitles::rank(found, &request);
            for subtitle in &ranked {
                println!("{:6.1} {} {:?}", subtitle.score, subtitle.is_suggested, subtitle.subtitle.release_name);
            }
            assert!(ranked[0].is_suggested && ranked[0].subtitle.release_name.as_ref().unwrap().contains(source));
        }
    }

    // for extension authors: MAGNOLIA_EXT_SCRIPT=my.rhai cargo test validate_external_script -- --ignored --nocapture
    #[test]
    #[ignore]
    fn validate_external_script() {
        let path = std::env::var("MAGNOLIA_EXT_SCRIPT").expect("MAGNOLIA_EXT_SCRIPT has to be the path of a script");
        let extension = extension(&std::fs::read_to_string(path).unwrap());
        println!("{:?} extension {}", extension.manifest.ext_type, extension.manifest.name);
        match extension.manifest.ext_type {
            ExtensionType::Tracker => {
                for result in tracker::search(&extension, &show_search("breaking bad", Some("tt0903747"))).unwrap() {
                    println!("{} | {} | {} seeds", result.title, result.size, result.seeds);
                }
            }
            ExtensionType::Subtitles => {
                let request = SubtitleRequest {
                    tmdb_id: "1396".to_string(),
                    imdb_id: Some("tt0903747".to_string()),
                    media_type: "tv".to_string(),
                    season: Some(1),
                    episode: Some(2),
                    ..Default::default()
                };
                println!("{} subtitles", subtitles::fetch(&extension, &request).unwrap().len());
            }
            ExtensionType::Debrid => println!("only its manifest can be checked without an account"),
        }
    }
}
