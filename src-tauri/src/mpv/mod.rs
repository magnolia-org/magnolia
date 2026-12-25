//! the video player. mpv draws into a native surface behind the transparent page.

mod embed;
mod event_loop;
mod ffi;
#[cfg(target_os = "linux")]
pub mod gtk_video;
mod handle;
mod property;
#[cfg_attr(target_os = "macos", path = "surface_macos.rs")]
mod surface;
mod wake_lock;

pub use embed::embed;
pub use handle::MpvHandle;

use std::sync::{Arc, Mutex};

pub type SharedMpv = Arc<Mutex<MpvHandle>>;
