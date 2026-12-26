//! a layer behind the page that mpv draws into, see native/macos_vk.m.

use std::ffi::c_void;

use super::ffi::embed::{mpv_vk_embed_set, MpvVkEmbed};
use super::handle::set_option;

unsafe extern "C" {
    fn magnolia_vk_attach(view: *mut c_void);
    fn magnolia_vk_sync(view: *mut c_void);
    fn magnolia_vk_detach();
    fn magnolia_vk_create_surface(
        data: *mut c_void,
        instance: *mut c_void,
        get_proc_addr: *mut c_void,
        surface: *mut u64,
    ) -> bool;
    fn magnolia_vk_presented(data: *mut c_void);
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
        let embed = MpvVkEmbed {
            data: std::ptr::null_mut(),
            surface_extension: c"VK_EXT_metal_surface".as_ptr(),
            create_surface: magnolia_vk_create_surface,
            presented: Some(magnolia_vk_presented),
        };
        unsafe {
            magnolia_vk_attach(target.view);
            mpv_vk_embed_set(&embed);
        }
        set_option(mpv, "gpu-api", "vulkan")?;
        set_option(mpv, "gpu-context", "embedvk")?;
        set_option(mpv, "vo", "gpu-next")?;
        Ok(Self)
    }

    /// fits the layer into the view again. only works on the main thread.
    pub fn sync(view: *mut c_void) {
        unsafe { magnolia_vk_sync(view) };
    }
}

impl Drop for VideoSurface {
    fn drop(&mut self) {
        unsafe {
            mpv_vk_embed_set(std::ptr::null());
            magnolia_vk_detach();
        }
    }
}
