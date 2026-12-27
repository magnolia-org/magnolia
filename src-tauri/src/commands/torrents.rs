//! torrents, the ones saved for a title, and planning what to play.

use magnolia_core::files::MediaFile;
use magnolia_core::playback::{EpisodePick, PlaybackPlan, PlaybackRequest, TorrentFiles};
use magnolia_core::torrent::{StreamStats, StreamStatus};
use magnolia_core::tracking::{EpisodeTorrent, Selection, ShowTorrents};
use serde::Serialize;

use super::{describe, CoreState};

#[tauri::command]
pub async fn prepare_stream(
    core: CoreState<'_>,
    handle_id: usize,
    file_index: usize,
    resume_fraction: Option<f64>,
) -> Result<(), String> {
    core.torrents.prepare_stream(handle_id, file_index, resume_fraction).await.map_err(describe)
}

#[tauri::command]
pub async fn get_stream_status(
    core: CoreState<'_>,
    handle_id: usize,
    file_index: usize,
) -> Result<StreamStatus, String> {
    core.torrents.stream_status(handle_id, file_index).await.map_err(describe)
}

#[tauri::command(async)]
pub fn get_stream_stats(core: CoreState<'_>, handle_id: usize, file_index: usize) -> Result<StreamStats, String> {
    core.torrents.stream_stats(handle_id, file_index).map_err(describe)
}

/// why the torrent stopped for good, none while it is fine.
#[tauri::command(async)]
pub fn get_stream_error(core: CoreState<'_>, handle_id: usize) -> Option<String> {
    core.torrents.stream_error(handle_id)
}

/// the parts of the video that are downloaded, as fractions of its length.
#[tauri::command]
pub async fn get_playable_ranges(
    core: CoreState<'_>,
    handle_id: usize,
    file_index: usize,
) -> Result<Vec<(f64, f64)>, String> {
    core.torrents.playable_ranges(handle_id, file_index).await.map_err(describe)
}

#[tauri::command]
pub async fn wipe_all_torrent_files(core: CoreState<'_>) -> Result<(), String> {
    core.torrents.wipe_downloads().await.map_err(describe)
}

#[tauri::command(async)]
pub fn save_torrent_selection(
    core: CoreState<'_>,
    show_id: u32,
    season: u32,
    episode: u32,
    magnet_link: String,
    file_index: usize,
    size: u64,
) {
    let size = Some(size).filter(|size| *size > 0);
    let torrent = EpisodeTorrent { magnet_link, file_index, size };
    core.selections.save(show_id, [Selection { season, episode, torrent }]);
}

#[tauri::command(async)]
pub fn get_saved_selection(
    core: CoreState<'_>,
    show_id: u32,
    season: u32,
    episode: u32,
) -> Option<EpisodeTorrent> {
    core.selections.get(show_id, season, episode)
}

#[tauri::command(async)]
pub fn get_all_torrent_selections(core: CoreState<'_>, show_id: u32) -> Option<ShowTorrents> {
    core.selections.get_show(show_id)
}

#[tauri::command(async)]
pub fn remove_torrent_all_assignments(core: CoreState<'_>, show_id: u32, magnet_link: String) {
    core.selections.remove_torrent(show_id, &magnet_link);
}

/// a debrid extension that streams torrents instead of the built-in client.
#[derive(Serialize)]
pub struct StreamingClient {
    id: String,
    name: String,
}

#[tauri::command(async)]
pub fn get_streaming_client(core: CoreState<'_>) -> Option<StreamingClient> {
    let extension = core.streaming_client()?;
    let name = extension.manifest.debrid_name.unwrap_or(extension.manifest.name);
    Some(StreamingClient { id: extension.id, name })
}

#[tauri::command]
pub async fn get_torrent_files(
    core: CoreState<'_>,
    magnet_link: String,
    season: Option<u32>,
    episode: Option<u32>,
    media_type: Option<String>,
) -> Result<TorrentFiles, String> {
    core.torrent_files(&magnet_link, season, episode, media_type).await
}

/// remembers a torrent for each episode. returns how many of them have the episode.
#[tauri::command]
pub async fn assign_episode_torrents(
    core: CoreState<'_>,
    show_id: u32,
    media_type: String,
    picks: Vec<EpisodePick>,
) -> Result<usize, String> {
    Ok(core.assign_episode_torrents(show_id, &media_type, picks).await)
}

#[tauri::command]
pub async fn auto_assign_torrent_files(
    core: CoreState<'_>,
    show_id: u32,
    media_type: String,
    season: u32,
    episode: u32,
    magnet_link: String,
    files: Vec<MediaFile>,
) -> Result<Option<MediaFile>, String> {
    Ok(core.auto_assign_files(show_id, &media_type, season, episode, &magnet_link, &files).await)
}

#[tauri::command]
pub async fn prepare_playback(core: CoreState<'_>, request: PlaybackRequest) -> Result<PlaybackPlan, String> {
    core.prepare_playback(request).await
}

/// none when nothing is saved for the episode.
#[tauri::command]
pub async fn prepare_saved_playback(
    core: CoreState<'_>,
    media_id: u32,
    media_type: String,
    season: Option<u32>,
    episode: Option<u32>,
) -> Result<Option<PlaybackPlan>, String> {
    core.prepare_saved_playback(media_id, &media_type, season, episode).await
}

/// none when the user has to choose what to play.
#[tauri::command]
pub async fn plan_quick_play(
    core: CoreState<'_>,
    media_id: u32,
    media_type: String,
) -> Result<Option<PlaybackPlan>, String> {
    core.plan_quick_play(media_id, &media_type).await
}

/// connects the saved torrent early, so pressing play finds it ready.
#[tauri::command]
pub async fn warm_up_playback(
    core: CoreState<'_>,
    media_id: u32,
    media_type: String,
    season: Option<u32>,
    episode: Option<u32>,
) -> Result<(), String> {
    core.warm_up_playback(media_id, &media_type, season, episode).await;
    Ok(())
}
