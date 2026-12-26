//! downloaded subtitles and imported subtitle packs.

use magnolia_core::subtitle_packs::ImportResult;
use magnolia_core::subtitles::{RankedSubtitle, SubtitleRequest};
use magnolia_core::tracking::EpisodeTorrent;
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::{AppHandle, State};

use super::CoreState;
use crate::subtitle_sync::SubtitleSync;

/// the best first. `automatic` leaves out the extensions that may only be asked by hand, and
/// `torrent` is what the video plays from.
#[tauri::command]
pub async fn find_subtitles(
    core: CoreState<'_>,
    request: SubtitleRequest,
    torrent: Option<EpisodeTorrent>,
    automatic: bool,
) -> Result<Vec<RankedSubtitle>, String> {
    Ok(core.find_subtitles(request, torrent, automatic).await)
}

/// returns where the file was saved.
#[tauri::command]
pub async fn download_subtitle(
    core: CoreState<'_>,
    url: String,
    encoding: Option<String>,
) -> Result<String, String> {
    core.subtitle_downloads.download(&url, encoding.as_deref()).await
}

/// moves the subtitles from outside the video that are shown to where people speak. goes on in the
/// background and emits `subtitle-sync-status` whenever there is news.
#[tauri::command]
pub fn start_subtitle_sync(app: AppHandle, sync: State<'_, SubtitleSync>) {
    sync.start(app);
}

#[tauri::command]
pub fn stop_subtitle_sync(sync: State<'_, SubtitleSync>) {
    sync.stop();
}

#[tauri::command(async)]
pub fn import_subtitle_pack(core: CoreState<'_>, show_id: i64, paths: Vec<String>) -> Result<ImportResult, String> {
    core.subtitle_packs.import(show_id, &paths)
}

#[tauri::command(async)]
pub fn get_subtitle_pack_for_episode(
    core: CoreState<'_>,
    show_id: i64,
    season: u32,
    episode: u32,
) -> Option<PathBuf> {
    core.subtitle_packs.episode_file(show_id, season, episode)
}

/// the covered episodes of every season.
#[tauri::command(async)]
pub fn get_subtitle_pack_coverage(core: CoreState<'_>, show_id: i64) -> HashMap<u32, Vec<u32>> {
    core.subtitle_packs.coverage(show_id)
}

#[tauri::command(async)]
pub fn remove_subtitle_pack_episode(
    core: CoreState<'_>,
    show_id: i64,
    season: u32,
    episode: u32,
) -> Result<(), String> {
    core.subtitle_packs.remove_episode(show_id, season, episode)
}

#[tauri::command(async)]
pub fn clear_subtitle_pack(core: CoreState<'_>, show_id: i64) -> Result<(), String> {
    core.subtitle_packs.clear(show_id)
}
