//! movies and episodes downloaded to watch offline.

use magnolia_core::downloads::{DownloadRequest, DownloadStatus, RequestedEpisode};
use magnolia_core::Core;
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

use super::CoreState;

/// runs the downloads and tells the page about every change.
pub fn run(app: AppHandle, core: Arc<Core>) {
    let mut changes = core.downloads.watch();
    tauri::async_runtime::spawn(core.run_downloads());
    tauri::async_runtime::spawn(async move {
        while changes.changed().await.is_ok() {
            let downloads = changes.borrow_and_update().clone();
            if let Err(e) = app.emit("downloads-changed", downloads) {
                log::warn!("failed to emit downloads-changed: {e}");
            }
        }
    });
}

#[tauri::command(async)]
pub fn get_downloads(core: CoreState<'_>) -> Vec<DownloadStatus> {
    core.downloads.list()
}

/// returns the episodes that need a torrent picked first.
#[tauri::command]
pub async fn start_downloads(
    core: CoreState<'_>,
    request: DownloadRequest,
) -> Result<Vec<RequestedEpisode>, String> {
    Ok(core.download(request))
}

#[tauri::command(async)]
pub fn pause_downloads(core: CoreState<'_>, ids: Vec<String>) {
    core.downloads.pause(&ids);
}

#[tauri::command(async)]
pub fn resume_downloads(core: CoreState<'_>, ids: Vec<String>) {
    core.downloads.resume(&ids);
}

/// cancels unfinished ones and deletes the files of the others.
#[tauri::command]
pub async fn remove_downloads(core: CoreState<'_>, ids: Vec<String>) -> Result<(), String> {
    core.downloads.remove(&ids).await;
    Ok(())
}

/// the details and seasons of a downloaded title, for when tmdb can't be reached.
#[tauri::command(async)]
pub fn get_saved_title(core: CoreState<'_>, media_id: u32, media_type: String) -> Option<Value> {
    core.downloads.saved_title(media_id, &media_type)
}

/// an image of a downloaded title as a data url, by the name of its file on tmdb.
#[tauri::command(async)]
pub fn get_saved_artwork(core: CoreState<'_>, file: String) -> Option<String> {
    core.downloads.saved_artwork(&file)
}
