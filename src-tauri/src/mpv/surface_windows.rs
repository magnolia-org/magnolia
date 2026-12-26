//! mpv's own child window behind the page. it follows the size of its parent by itself.

use std::ffi::c_void;

use super::handle::set_option;

/// the window mpv draws into.
#[derive(Debug, Clone, Copy)]
pub struct NativeWindow {
    pub hwnd: isize,
}

pub struct VideoSurface;

impl VideoSurface {
    /// `mpv` has to be initialized.
    pub fn attach(mpv: *mut c_void, target: &NativeWindow) -> Result<Self, String> {
        set_option(mpv, "wid", &target.hwnd.to_string())?;
        set_option(mpv, "gpu-api", "d3d11")?;
        set_option(mpv, "vo", "gpu-next")?;
        Ok(Self)
    }
}
