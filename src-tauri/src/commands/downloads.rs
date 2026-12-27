//! movies and episodes downloaded to watch offline.

use magnolia_core::downloads::{DownloadRequest, DownloadStatus, RequestedEpisode, SavedTitle, TitleId};
use magnolia_core::Core;
use std::sync::Arc;
use tauri::http::{header, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, UriSchemeContext, Wry};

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

/// watched ones that were to be deleted stay.
#[tauri::command(async)]
pub fn keep_downloads(core: CoreState<'_>, ids: Vec<String>) {
    core.downloads.keep(&ids);
}

/// the page has asked for the episodes after these.
#[tauri::command(async)]
pub fn forget_next_episodes(core: CoreState<'_>, ids: Vec<String>) {
    core.downloads.forget_next(&ids);
}

/// holds every download while there is no connection, or the user doesn't want to use it.
#[tauri::command(async)]
pub fn set_offline(core: CoreState<'_>, offline: bool) {
    core.downloads.set_offline(offline);
}

/// titles whose downloads can't be shown offline yet, for the page to pass to `save_title`.
#[tauri::command(async)]
pub fn get_unsaved_titles(core: CoreState<'_>) -> Vec<TitleId> {
    core.downloads.unsaved_titles()
}

#[tauri::command]
pub async fn save_title(
    core: CoreState<'_>,
    media_id: u32,
    media_type: String,
    title: SavedTitle,
) -> Result<(), String> {
    core.downloads.save_title(&TitleId { media_id, media_type }, title).await.map_err(|e| e.to_string())
}

/// gets the images of saved titles that aren't there yet, which goes on after this returns.
#[tauri::command(async)]
pub fn complete_saved_images(core: CoreState<'_>) {
    let core = core.inner().clone();
    tauri::async_runtime::spawn(async move { core.downloads.complete_pictures().await });
}

/// what `save_title` kept of a downloaded title.
#[tauri::command(async)]
pub fn get_saved_title(core: CoreState<'_>, media_id: u32, media_type: String) -> Option<SavedTitle> {
    core.downloads.saved_title(media_id, &media_type)
}

/// serves the images of downloaded titles by the name of their file on tmdb, such as "/abc.jpg".
pub fn serve_saved_image(app: &UriSchemeContext<'_, Wry>, path: &str) -> Response<Vec<u8>> {
    let core = app.app_handle().state::<Arc<Core>>();
    let image = core.downloads.saved_image(path);
    // the page reads colors out of them
    let response = Response::builder().header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    let response = match image {
        Some(image) => response.header(header::CONTENT_TYPE, image.mime_type).body(image.content),
        None => response.status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    response.expect("the headers are valid")
}
