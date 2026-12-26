//! watch tracking, my list, settings and other saved state.

use magnolia_core::anime::TmdbEpisodeDate;
use magnolia_core::settings::Settings;
use magnolia_core::track_preferences::{SubtitlePick, TrackPreference};
use magnolia_core::watch_progress::ProgressUpdate;
use magnolia_core::watch_state::{ProgressEntry, ResumeTarget, SeasonInfo, WatchHistoryEntry};
use serde_json::Value;
use std::collections::HashMap;
use tauri::AppHandle;

use super::{notify_watch_state_changed, CoreState};

/// tmdb episodes that play from one file, as (season, episode).
type EpisodeGroup = Vec<(u32, u32)>;

#[tauri::command(async)]
pub fn record_watch_progress(app: AppHandle, core: CoreState<'_>, update: ProgressUpdate) -> Option<ProgressEntry> {
    let entry = core.record_watch_progress(update);
    if entry.is_some() {
        notify_watch_state_changed(&app);
    }
    entry
}

/// compares an anime with anilist to find the tmdb episodes that air as one. none for shows that
/// aren't anime, and for those anilist can't place.
#[tauri::command]
pub async fn find_episode_groups(
    core: CoreState<'_>,
    tmdb_id: u32,
    episodes: Vec<TmdbEpisodeDate>,
) -> Result<Option<Vec<EpisodeGroup>>, String> {
    Ok(core.anime_numbering(tmdb_id, &episodes).await.map(|numbering| numbering.split_groups()))
}

/// what `find_episode_groups` found the last time.
#[tauri::command(async)]
pub fn get_episode_groups(core: CoreState<'_>, media_id: u32) -> Vec<EpisodeGroup> {
    core.episode_groups(media_id)
}

#[tauri::command(async)]
pub fn get_watch_history(core: CoreState<'_>) -> Vec<WatchHistoryEntry> {
    core.watch_history_sorted()
}

#[tauri::command(async)]
pub fn remove_watch_history_item(app: AppHandle, core: CoreState<'_>, media_id: u32, media_type: String) {
    core.watch_history.remove(media_id, &media_type);
    notify_watch_state_changed(&app);
}

#[tauri::command(async)]
pub fn clear_watch_history(app: AppHandle, core: CoreState<'_>) {
    core.watch_history.clear();
    notify_watch_state_changed(&app);
}

#[tauri::command(async)]
pub fn get_watch_progress(core: CoreState<'_>) -> HashMap<String, Value> {
    core.watch_progress.get_all_with_watched()
}

#[tauri::command(async)]
pub fn set_watch_progress(app: AppHandle, core: CoreState<'_>, progress: HashMap<String, Value>) {
    core.watch_progress.set_all(progress);
    notify_watch_state_changed(&app);
}

#[tauri::command(async)]
pub fn get_resume_target(
    core: CoreState<'_>,
    media_id: u32,
    media_type: String,
    seasons: Vec<SeasonInfo>,
    progress: Option<Value>,
) -> Option<ResumeTarget> {
    core.resume_target(media_id, &media_type, &seasons, progress)
}

#[tauri::command(async)]
pub fn get_my_list(core: CoreState<'_>) -> Vec<Value> {
    core.my_list.get()
}

#[tauri::command(async)]
pub fn set_my_list(core: CoreState<'_>, items: Vec<Value>) {
    core.my_list.set(items);
}

/// returns the list after the change.
#[tauri::command(async)]
pub fn toggle_my_list_item(core: CoreState<'_>, item: Value) -> Vec<Value> {
    core.my_list.toggle(item)
}

#[tauri::command(async)]
pub fn save_track_preference(core: CoreState<'_>, magnet_link: String, preference: TrackPreference) {
    core.track_preferences.save(magnet_link, preference);
}

#[tauri::command(async)]
pub fn get_track_preference(core: CoreState<'_>, magnet_link: String) -> Option<TrackPreference> {
    core.track_preferences.get(&magnet_link)
}

#[tauri::command(async)]
pub fn save_subtitle_pick(core: CoreState<'_>, show_id: i64, pick: Option<SubtitlePick>) {
    core.track_preferences.save_pick(show_id, pick);
}

#[tauri::command(async)]
pub fn get_subtitle_pick(core: CoreState<'_>, show_id: i64) -> Option<SubtitlePick> {
    core.track_preferences.pick(show_id)
}

#[tauri::command(async)]
pub fn save_settings(core: CoreState<'_>, settings: Settings) {
    core.settings.save(settings);
}

#[tauri::command(async)]
pub fn get_settings(core: CoreState<'_>) -> Settings {
    core.settings.get()
}

#[tauri::command(async)]
pub fn check_is_anime(
    core: CoreState<'_>,
    tmdb_id: u32,
    media_type: String,
    genre_ids: Vec<u32>,
    original_language: Option<String>,
) -> bool {
    core.is_anime(tmdb_id, Some(&media_type), &genre_ids, original_language.as_deref())
}
