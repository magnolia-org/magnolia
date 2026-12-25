//! magnolia's own vulkan layer, see native/macos_vk.m. soia_utils only draws with vulkan when given
//! a signed key, and through opengl and the cpu otherwise.

use std::ffi::c_void;

use super::handle::set_option;

unsafe extern "C" {
    static ra_ctx_vulkan_soia: u8;
    fn magnolia_vk_attach(view: *mut c_void);
    fn magnolia_vk_sync(view: *mut c_void);
    fn magnolia_vk_detach();
}

/// the view mpv draws into.
#[derive(Debug, Clone, Copy)]
pub struct NativeWindow {
    pub view: *mut c_void,
}

/// there is one layer for the whole app.
pub struct VideoSurface;

impl VideoSurface {
    /// `mpv` has to be initialized. only works on the main thread.
    pub fn attach(mpv: *mut c_void, target: &NativeWindow) -> Result<Self, String> {
        // libmpv looks this up by name when it loads, so the linker mustn't drop it
        std::hint::black_box(&raw const ra_ctx_vulkan_soia);
        set_option(mpv, "gpu-api", "vulkan")?;
        set_option(mpv, "gpu-context", "magnoliavk")?;
        set_option(mpv, "vo", "gpu-next")?;
        unsafe { magnolia_vk_attach(target.view) };
        Ok(Self)
    }

    /// fits the layer into the view again. only works on the main thread.
    pub fn sync(view: *mut c_void) {
        unsafe { magnolia_vk_sync(view) };
    }
}

impl Drop for VideoSurface {
    fn drop(&mut self) {
        unsafe { magnolia_vk_detach() };
    }
}
