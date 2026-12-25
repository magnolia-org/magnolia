//! downloaded subtitles and imported subtitle packs.

use magnolia_core::subtitle_packs::ImportResult;
use std::collections::HashMap;
use std::path::PathBuf;

use super::CoreState;

/// returns where the file was saved.
#[tauri::command]
pub async fn download_subtitle(core: CoreState<'_>, url: String) -> Result<String, String> {
    core.subtitle_downloads.download(&url).await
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
