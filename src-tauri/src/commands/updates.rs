//! finds, downloads and installs new versions from github.

use magnolia_core::net;
use semver::Version;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Write;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tempfile::TempDir;

const LATEST_RELEASE: &str = "https://api.github.com/repos/magnolia-org/magnolia/releases/latest";
/// newest first, previews included.
const RECENT_RELEASES: &str = "https://api.github.com/repos/magnolia-org/magnolia/releases?per_page=30";
const DOWNLOADS: &str = "https://github.com/magnolia-org/magnolia/releases/download/";
/// far more than any installer needs.
const MAX_INSTALLER_SIZE: usize = 1024 * net::MEGABYTE;

#[cfg(target_os = "windows")]
const INSTALLER_NAME: &str = "magnolia-setup.exe";
#[cfg(not(target_os = "windows"))]
const INSTALLER_NAME: &str = "magnolia-update.zip";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    assets: Vec<Asset>,
}

impl Release {
    fn version(&self) -> Result<Version, semver::Error> {
        Version::parse(self.tag_name.trim_start_matches('v'))
    }
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// "sha256:" and the hash in hex, worked out by github when the file was uploaded
    digest: Option<String>,
}

/// what the page sees of an update.
#[derive(Serialize)]
pub struct AvailableUpdate {
    version: String,
    /// where its changes are described
    page_url: String,
    /// false on linux, where the package manager installs updates
    can_install: bool,
}

/// the update being installed. the page only ever says "go on", never which file.
#[derive(Default)]
pub struct Updater {
    installer: Mutex<Option<Asset>>,
    /// a private folder with the checked installer
    downloaded: Mutex<Option<TempDir>>,
}

/// none when this is the newest version.
#[tauri::command]
pub async fn check_for_update(app: AppHandle, updater: State<'_, Updater>) -> Result<Option<AvailableUpdate>, String> {
    let current = &app.package_info().version;
    // github leaves previews out of the latest release, so only those who run one hear of the next
    let release = if current.pre.is_empty() {
        fetch::<Release>(LATEST_RELEASE).await?
    } else {
        let releases = fetch::<Vec<Release>>(RECENT_RELEASES).await?;
        newest_release(releases).ok_or("there are no releases")?
    };

    let newest = release.version().map_err(|e| format!("release {}: {e}", release.tag_name))?;
    if newest <= *current {
        return Ok(None);
    }
    let version = newest.to_string();

    let can_install = cfg!(not(target_os = "linux"));
    let installer = pick_installer(&release.assets, std::env::consts::OS, std::env::consts::ARCH);
    if can_install && installer.is_none() {
        log::warn!("version {version} has no installer for this computer");
        return Ok(None);
    }
    *updater.installer.lock().map_err(|e| e.to_string())? = installer.cloned();
    Ok(Some(AvailableUpdate { version, page_url: release.html_url, can_install }))
}

/// emits `update-download-progress` with the percentage.
#[tauri::command]
pub async fn download_update(app: AppHandle, updater: State<'_, Updater>) -> Result<(), String> {
    let installer = updater.installer.lock().map_err(|e| e.to_string())?.clone();
    let installer = installer.ok_or("there is no update to download")?;
    let folder = download(&installer, |percent| {
        let _ = app.emit("update-download-progress", percent);
    })
    .await?;
    *updater.downloaded.lock().map_err(|e| e.to_string())? = Some(folder);
    Ok(())
}

/// closes the app when it works.
#[tauri::command]
pub async fn install_update(app: AppHandle, updater: State<'_, Updater>) -> Result<(), String> {
    let folder = updater.downloaded.lock().map_err(|e| e.to_string())?.take();
    let folder = folder.ok_or("the update isn't downloaded")?;
    install(folder)?;
    app.exit(0);
    Ok(())
}

fn client() -> Result<reqwest::Client, String> {
    // github turns away clients without a name
    reqwest::Client::builder().user_agent("magnolia").https_only(true).build().map_err(|e| e.to_string())
}

async fn fetch<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    client()?.get(url).send().await
        .and_then(|response| response.error_for_status())
        .map_err(|e| e.to_string())?
        .json().await
        .map_err(|e| e.to_string())
}

/// the highest version, whether it is a preview or not. tags that aren't versions are skipped.
fn newest_release(releases: Vec<Release>) -> Option<Release> {
    releases.into_iter()
        .filter_map(|release| Some((release.version().ok()?, release)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, release)| release)
}

/// windows has an .exe, macos zipped apps named like "Magnolia_3.0.0_arm64-macos.zip".
fn pick_installer<'a>(assets: &'a [Asset], os: &str, architecture: &str) -> Option<&'a Asset> {
    match os {
        "windows" => assets.iter().find(|asset| asset.name.ends_with(".exe")),
        "macos" => {
            let names = if architecture == "aarch64" { ["arm64", "aarch64"] } else { ["x64", "x86_64"] };
            assets.iter().find(|asset| {
                asset.name.ends_with("-macos.zip") && names.iter().any(|name| asset.name.contains(name))
            })
        }
        _ => None,
    }
}

/// returns the folder with the installer, once it is sure to be the file github has.
async fn download(installer: &Asset, on_progress: impl Fn(u64)) -> Result<TempDir, String> {
    if !installer.browser_download_url.starts_with(DOWNLOADS) {
        return Err("the update isn't one of magnolia's releases".to_string());
    }
    let expected = installer.digest.as_deref().and_then(|digest| digest.strip_prefix("sha256:"));
    let expected = expected.ok_or("github has no checksum for the update")?;

    // only we can read and write in there
    let folder = tempfile::Builder::new().prefix("magnolia-update").tempdir().map_err(|e| e.to_string())?;
    let mut file = File::create(folder.path().join(INSTALLER_NAME)).map_err(|e| e.to_string())?;

    let mut response = client()?.get(&installer.browser_download_url).send().await
        .and_then(|response| response.error_for_status())
        .map_err(|e| e.to_string())?;
    let total = response.content_length().unwrap_or(0);
    let mut received = 0;
    let mut hash = Sha256::new();
    let mut last_percent = 0;
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        received += chunk.len();
        if received > MAX_INSTALLER_SIZE {
            return Err("the update is far too large".to_string());
        }
        hash.update(&chunk);
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        let percent = (received as u64 * 100).checked_div(total).unwrap_or(0);
        if percent != last_percent {
            last_percent = percent;
            on_progress(percent);
        }
    }

    let actual: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    if !actual.eq_ignore_ascii_case(expected) {
        return Err("the update was damaged on the way".to_string());
    }
    Ok(folder)
}

/// a script swaps the app once it has quit, and opens the new one.
#[cfg(target_os = "macos")]
fn install(folder: TempDir) -> Result<(), String> {
    use std::process::{Command, Stdio};
    const SCRIPT: &str = include_str!("../../resources/macos_update.sh");

    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = executable.ancestors().find(|path| path.extension().is_some_and(|extension| extension == "app"));
    let app = app.ok_or("only an installed app can be updated")?;

    // from here on the script cleans the folder up
    let folder = folder.keep();
    let script = folder.join("update.sh");
    std::fs::write(&script, SCRIPT).map_err(|e| e.to_string())?;
    Command::new("/bin/bash")
        .arg(&script)
        .arg(&folder)
        .arg(app)
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("failed to start the update: {e}"))?;
    Ok(())
}

/// the installer closes the app by itself, so this only returns when something went wrong.
#[cfg(target_os = "windows")]
fn install(folder: TempDir) -> Result<(), String> {
    let installer = folder.path().join(INSTALLER_NAME);
    // silent, and opens the app again afterwards
    let status = std::process::Command::new(installer).args(["/S", "/R"]).status();
    if status.map_err(|e| format!("failed to run the installer: {e}"))?.success() {
        Ok(())
    } else {
        Err("the installer failed".to_string())
    }
}

#[cfg(target_os = "linux")]
fn install(_folder: TempDir) -> Result<(), String> {
    Err("updates are installed by the package manager".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset { name: name.to_string(), browser_download_url: format!("{DOWNLOADS}v3.0.0/{name}"), digest: None }
    }

    #[test]
    fn every_computer_gets_its_own_installer() {
        let assets = ["Magnolia_3.0.0_amd64.deb", "Magnolia_3.0.0_arm64-macos.zip", "Magnolia_3.0.0_x64-setup.exe"].map(asset);
        let pick = |os, architecture| pick_installer(&assets, os, architecture).map(|asset| asset.name.as_str());
        assert_eq!(pick("macos", "aarch64"), Some("Magnolia_3.0.0_arm64-macos.zip"));
        assert_eq!(pick("macos", "x86_64"), None);
        assert_eq!(pick("windows", "x86_64"), Some("Magnolia_3.0.0_x64-setup.exe"));
        assert_eq!(pick("linux", "x86_64"), None);
    }

    #[test]
    fn previews_lead_to_the_newest_version() {
        let newest = |tags: &[&str]| {
            let releases = tags.iter().map(|tag| Release {
                tag_name: tag.to_string(),
                html_url: String::new(),
                assets: Vec::new(),
            });
            newest_release(releases.collect()).map(|release| release.tag_name)
        };
        assert_eq!(newest(&["v2.9.1", "v3.0.0-beta.2", "v3.0.0-beta.10", "nightly"]).as_deref(), Some("v3.0.0-beta.10"));
        assert_eq!(newest(&["v3.0.0-beta.2", "v3.0.0"]).as_deref(), Some("v3.0.0"));
        assert_eq!(newest(&["nightly"]), None);
    }

    #[tokio::test]
    #[ignore = "asks github"]
    async fn recent_releases_can_be_read() {
        assert!(newest_release(fetch(RECENT_RELEASES).await.unwrap()).is_some());
    }

    #[tokio::test]
    async fn unchecked_downloads_are_refused() {
        let mut installer = asset("Magnolia.zip");
        assert!(download(&installer, |_| {}).await.unwrap_err().contains("checksum"));
        installer.browser_download_url = "https://github.com/someone/magnolia/releases/download/a.zip".to_string();
        assert!(download(&installer, |_| {}).await.unwrap_err().contains("releases"));
    }

    #[tokio::test]
    #[ignore = "downloads a release"]
    async fn a_release_passes_its_checksum() {
        let release: Release = fetch(LATEST_RELEASE).await.unwrap();
        let mut installer = pick_installer(&release.assets, "windows", "x86_64").unwrap().clone();
        assert!(download(&installer, |_| {}).await.unwrap().path().join(INSTALLER_NAME).is_file());
        installer.digest = Some(format!("sha256:{}", "0".repeat(64)));
        assert!(download(&installer, |_| {}).await.unwrap_err().contains("damaged"));
    }
}
