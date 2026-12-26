//! the video player. mpv draws into a native surface behind the transparent page.

mod embed;
mod event_loop;
mod ffi;
#[cfg(target_os = "linux")]
pub mod gtk_video;
mod handle;
#[cfg(target_os = "linux")]
mod hdr_wayland;
mod listen;
mod property;
#[cfg_attr(target_os = "macos", path = "surface_macos.rs")]
#[cfg_attr(target_os = "windows", path = "surface_windows.rs")]
#[cfg_attr(target_os = "linux", path = "surface_wayland.rs")]
mod surface;
#[cfg(target_os = "linux")]
mod vulkan;
mod wake_lock;

pub use embed::embed;
pub use handle::MpvHandle;
pub use listen::{listen, Part};

use std::sync::{Arc, Mutex};

pub type SharedMpv = Arc<Mutex<MpvHandle>>;
