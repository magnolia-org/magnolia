//! what the page can ask for. most of it is answered by magnolia-core.

pub mod downloads;
pub mod extensions;
pub mod external;
pub mod library;
pub mod player;
pub mod search;
pub mod subtitles;
pub mod torrents;
pub mod updates;
pub mod window;

use magnolia_core::Core;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

pub type CoreState<'a> = tauri::State<'a, Arc<Core>>;

/// a failure with everything that led to it, for the page.
fn describe(error: anyhow::Error) -> String {
    format!("{error:#}")
}

/// the page then reloads watch progress and history.
fn notify_watch_state_changed(app: &AppHandle) {
    if let Err(e) = app.emit("watch-state-changed", ()) {
        log::warn!("failed to emit watch-state-changed: {e}");
    }
}
