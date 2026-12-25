//! extension management and debrid streaming.

use magnolia_core::extensions::{DebridFile, ExtensionInfo};
use magnolia_core::subtitles::{Subtitle, SubtitleRequest};
use std::collections::HashMap;

use super::CoreState;

#[tauri::command(async)]
pub fn list_extensions(core: CoreState<'_>) -> Vec<ExtensionInfo> {
    core.extensions.list()
}

#[tauri::command]
pub async fn install_extension_from_path(core: CoreState<'_>, path: String) -> Result<(), String> {
    core.extensions.install_from_path(&path).await
}

#[tauri::command]
pub async fn install_extension_from_url(core: CoreState<'_>, url: String) -> Result<(), String> {
    core.extensions.install_from_url(&url).await
}

#[tauri::command(async)]
pub fn remove_extension(core: CoreState<'_>, id: String) -> Result<(), String> {
    core.extensions.remove(&id)
}

#[tauri::command(async)]
pub fn set_extension_enabled(core: CoreState<'_>, id: String, enabled: bool) -> Result<(), String> {
    core.extensions.set_enabled(&id, enabled)
}

#[tauri::command(async)]
pub fn set_extension_field_values(
    core: CoreState<'_>,
    id: String,
    values: HashMap<String, String>,
) -> Result<(), String> {
    core.extensions.set_field_values(&id, values)
}

/// `automatic` leaves out the extensions that may only be asked by hand.
#[tauri::command]
pub async fn fetch_extension_subtitles(
    core: CoreState<'_>,
    request: SubtitleRequest,
    automatic: bool,
) -> Result<Vec<Subtitle>, String> {
    Ok(core.extensions.fetch_subtitles(request, automatic).await)
}

/// the url the file streams from.
#[tauri::command]
pub async fn resolve_debrid_stream(core: CoreState<'_>, id: String, file: DebridFile) -> Result<String, String> {
    core.extensions.resolve_debrid_stream(&id, file).await
}
