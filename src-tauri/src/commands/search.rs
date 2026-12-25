//! torrent search.

use magnolia_core::search::{
    magnet, parse_release, ReleaseInfo, SearchEvent, SearchResult, TorrentSearchRequest, TorrentSearchResponse,
};
use std::path::Path;
use tauri::ipc::Channel;

use super::{describe, CoreState};

/// streams progress and results to `on_event` as trackers answer, then returns
/// every result, best first. starting a search cancels the one before it.
#[tauri::command]
pub async fn search_torrents(
    core: CoreState<'_>,
    request: TorrentSearchRequest,
    on_event: Channel<SearchEvent>,
) -> Result<TorrentSearchResponse, String> {
    let emit = |event| {
        if let Err(e) = on_event.send(event) {
            log::warn!("failed to send a search event: {e}");
        }
    };
    Ok(core.search_torrents_streaming(request, emit).await)
}

#[tauri::command]
pub fn cancel_torrent_search(core: CoreState<'_>) {
    core.cancel_torrent_search();
}

#[tauri::command(async)]
pub fn get_tracker_preference(core: CoreState<'_>) -> Vec<String> {
    core.settings.get().tracker_preference
}

#[tauri::command(async)]
pub fn set_tracker_preference(core: CoreState<'_>, trackers: Vec<String>) {
    core.settings.set_tracker_preference(trackers);
}

/// a search result for a magnet link the user pasted.
#[tauri::command]
pub fn parse_magnet_link(link: String) -> Result<SearchResult, String> {
    magnet::result_from_magnet(&link)
}

/// a search result for a .torrent file the user picked.
#[tauri::command(async)]
pub fn open_torrent_file(core: CoreState<'_>, path: String) -> Result<SearchResult, String> {
    let magnet = core.torrents.import_torrent_file(Path::new(&path)).map_err(describe)?;
    magnet::result_from_magnet(&magnet)
}

#[tauri::command]
pub fn parse_release_title(title: String) -> ReleaseInfo {
    parse_release(&title)
}
