//! streaming through a debrid extension.

use serde::{Deserialize, Serialize};

use super::{engine, LoadedExtension};
use crate::files::MediaFile;
use crate::net;

/// what `list_files(ctx)` gets to know.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebridTorrent {
    pub magnet: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub media_type: Option<String>,
}

/// what `resolve(ctx)` gets to know.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebridFile {
    #[serde(flatten)]
    pub torrent: DebridTorrent,
    /// the id `list_files` gave the file that will be played
    pub file_id: Option<i64>,
    pub file_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScriptFile {
    id: i64,
    name: String,
    size: Option<i64>,
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScriptStream {
    url: String,
}

/// every file of a torrent. which one is played is decided by magnolia, not by the script.
pub fn list_files(extension: &LoadedExtension, torrent: &DebridTorrent) -> Result<Vec<MediaFile>, String> {
    let files: Vec<ScriptFile> = engine::call_for_list(extension, "list_files", torrent)?;
    let complete = |file: ScriptFile| {
        Some(MediaFile {
            index: usize::try_from(file.id).ok()?,
            size: file.size.and_then(|size| size.try_into().ok()).unwrap_or(0),
            path: file.path.unwrap_or_else(|| file.name.clone()),
            name: file.name,
        })
    };
    Ok(files.into_iter().filter_map(complete).collect())
}

/// the address a file can be streamed from. scripts return it as a string or as `#{ url }`.
pub fn resolve(extension: &LoadedExtension, file: &DebridFile) -> Result<String, String> {
    let answer = engine::call(extension, "resolve", file)?;
    let url = match answer.clone().into_string() {
        Ok(url) => url,
        Err(_) => rhai::serde::from_dynamic::<ScriptStream>(&answer).map_err(|e| format!("resolve() must return a url: {e}"))?.url,
    };
    let url = url.trim();
    if net::is_web_url(url) {
        Ok(url.to_string())
    } else {
        Err("resolve() didn't return a web address".to_string())
    }
}
