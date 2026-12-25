//! soia_utils, a bundled library that puts mpv's picture into a window on windows and wayland.

use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

const FRAME_INTERVAL: Duration = Duration::from_millis(8);

#[derive(Debug, Clone, Copy)]
#[repr(i32)]
pub enum EmbedMode {
    #[cfg(target_os = "windows")]
    ChildWindow = 1,
    #[cfg(target_os = "linux")]
    RenderContext = 2,
}

/// the window mpv draws into.
#[derive(Debug, Clone, Copy)]
pub struct NativeWindow {
    pub window: *const c_void,
    /// the connection to the display server, where there is one
    pub display: *const c_void,
    pub mode: EmbedMode,
}

#[repr(C)]
struct SoiaUtils {
    _private: [u8; 0],
}

#[link(name = "soia_utils")]
unsafe extern "C" {
    fn soia_utils_create(
        mpv: *mut c_void,
        window: *const c_void,
        display: *const c_void,
        mode: c_int,
        auth_payload: *const c_char,
        auth_signature: *const c_char,
    ) -> *mut SoiaUtils;
    fn soia_utils_render_target_resize(utils: *mut SoiaUtils, width: u32, height: u32);
    fn soia_utils_uses_render_context(utils: *mut SoiaUtils) -> c_int;
    fn soia_utils_render_context_update(utils: *mut SoiaUtils);
    fn soia_utils_destroy(utils: *mut SoiaUtils);
}

pub struct VideoSurface {
    utils: *mut SoiaUtils,
    render_loop: Option<RenderLoop>,
}

// SAFETY: soia_utils locks its state itself
unsafe impl Send for VideoSurface {}

impl VideoSurface {
    /// `mpv` has to be initialized, and outlive the surface.
    pub fn attach(mpv: *mut c_void, target: &NativeWindow) -> Result<Self, String> {
        let utils = unsafe {
            soia_utils_create(
                mpv,
                target.window,
                target.display,
                target.mode as c_int,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if utils.is_null() {
            return Err("soia_utils couldn't embed the player into the window".to_string());
        }
        let needs_render_loop = unsafe { soia_utils_uses_render_context(utils) } != 0;
        let render_loop = needs_render_loop.then(|| RenderLoop::start(utils)).transpose();
        let render_loop = render_loop.map_err(|e| format!("failed to start drawing: {e}"))?;
        Ok(Self { utils, render_loop })
    }

    /// `width` and `height` are in physical pixels.
    pub fn resize(&self, width: u32, height: u32) {
        unsafe { soia_utils_render_target_resize(self.utils, width, height) };
    }
}

impl Drop for VideoSurface {
    fn drop(&mut self) {
        // it draws with `utils`, so it has to end first
        self.render_loop = None;
        unsafe { soia_utils_destroy(self.utils) };
    }
}

struct RenderLoop {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RenderLoop {
    fn start(utils: *mut SoiaUtils) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let should_stop = stop.clone();
        // raw pointers can't move to another thread
        let utils = utils as usize;
        let thread = std::thread::Builder::new().name("mpv-render".into()).spawn(move || {
            while !should_stop.load(Ordering::Relaxed) {
                unsafe { soia_utils_render_context_update(utils as *mut SoiaUtils) };
                std::thread::sleep(FRAME_INTERVAL);
            }
        })?;
        Ok(Self { stop, thread: Some(thread) })
    }
}

impl Drop for RenderLoop {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
