//! the parts of libmpv's client api that are used, see mpv/client.h.

use std::ffi::{c_char, c_int, c_void};

// c could hand over a number that no enum variant has, so these stay plain numbers
pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;
pub const MPV_FORMAT_NODE: c_int = 6;
pub const MPV_FORMAT_NODE_ARRAY: c_int = 7;
pub const MPV_FORMAT_NODE_MAP: c_int = 8;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_LOG_MESSAGE: c_int = 2;
pub const MPV_EVENT_START_FILE: c_int = 6;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_SEEK: c_int = 20;
pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;
pub const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

pub const MPV_LOG_LEVEL_ERROR: c_int = 20;

#[repr(C)]
pub struct MpvNode {
    pub value: MpvNodeValue,
    pub format: c_int,
}

#[repr(C)]
pub union MpvNodeValue {
    pub string: *const c_char,
    pub flag: c_int,
    pub int64: i64,
    pub double: f64,
    pub list: *const MpvNodeList,
}

#[repr(C)]
pub struct MpvNodeList {
    pub count: c_int,
    pub values: *const MpvNode,
    /// only set for maps
    pub keys: *const *const c_char,
}

#[repr(C)]
pub struct MpvEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *const c_void,
}

#[repr(C)]
pub struct MpvEventProperty {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *const c_void,
}

#[repr(C)]
pub struct MpvEventEndFile {
    pub reason: c_int,
    pub error: c_int,
}

#[repr(C)]
pub struct MpvEventLogMessage {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

unsafe extern "C" {
    pub fn mpv_create() -> *mut c_void;
    pub fn mpv_create_client(ctx: *mut c_void, name: *const c_char) -> *mut c_void;
    pub fn mpv_initialize(ctx: *mut c_void) -> c_int;
    pub fn mpv_destroy(ctx: *mut c_void);
    pub fn mpv_error_string(error: c_int) -> *const c_char;
    pub fn mpv_command(ctx: *mut c_void, args: *const *const c_char) -> c_int;
    pub fn mpv_set_option_string(ctx: *mut c_void, name: *const c_char, value: *const c_char) -> c_int;
    #[cfg(target_os = "linux")]
    pub fn mpv_set_property_async(
        ctx: *mut c_void,
        reply_userdata: u64,
        name: *const c_char,
        format: c_int,
        data: *mut c_void,
    ) -> c_int;
    pub fn mpv_get_property_string(ctx: *mut c_void, name: *const c_char) -> *mut c_char;
    pub fn mpv_get_property(ctx: *mut c_void, name: *const c_char, format: c_int, data: *mut c_void) -> c_int;
    pub fn mpv_observe_property(ctx: *mut c_void, reply_userdata: u64, name: *const c_char, format: c_int) -> c_int;
    pub fn mpv_request_log_messages(ctx: *mut c_void, min_level: *const c_char) -> c_int;
    pub fn mpv_wait_event(ctx: *mut c_void, timeout: f64) -> *const MpvEvent;
    pub fn mpv_free(data: *mut c_void);
}

/// drawing into a vulkan surface of our own, see mpv/embed_vk.h of magnolia-org/mpv.
#[cfg(unix)]
pub mod embed {
    #[cfg(target_os = "linux")]
    use std::ffi::c_int;
    use std::ffi::{c_char, c_void};

    #[repr(C)]
    pub struct MpvVkEmbed {
        pub data: *mut c_void,
        pub surface_extension: *const c_char,
        pub create_surface: unsafe extern "C" fn(
            data: *mut c_void,
            instance: *mut c_void,
            get_proc_addr: *mut c_void,
            surface: *mut u64,
        ) -> bool,
        pub presented: Option<unsafe extern "C" fn(data: *mut c_void)>,
    }

    unsafe extern "C" {
        pub fn mpv_vk_embed_set(embed: *const MpvVkEmbed);
        #[cfg(target_os = "linux")]
        pub fn mpv_vk_embed_resize(width: c_int, height: c_int);
    }
}

/// rendering into our own widget, see mpv/render.h and mpv/render_gl.h.
#[cfg(target_os = "linux")]
pub mod render {
    use std::ffi::{c_char, c_int, c_void};

    pub const MPV_RENDER_PARAM_INVALID: c_int = 0;
    pub const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
    pub const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
    pub const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
    pub const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;
    pub const MPV_RENDER_PARAM_X11_DISPLAY: c_int = 8;
    pub const MPV_RENDER_PARAM_SW_SIZE: c_int = 17;
    pub const MPV_RENDER_PARAM_SW_FORMAT: c_int = 18;
    pub const MPV_RENDER_PARAM_SW_STRIDE: c_int = 19;
    pub const MPV_RENDER_PARAM_SW_POINTER: c_int = 20;
    pub const MPV_RENDER_UPDATE_FRAME: u64 = 1;

    #[repr(C)]
    pub struct MpvRenderParam {
        pub ty: c_int,
        pub data: *mut c_void,
    }

    #[repr(C)]
    pub struct MpvOpenGlInitParams {
        pub get_proc_address: Option<unsafe extern "C" fn(ctx: *mut c_void, name: *const c_char) -> *mut c_void>,
        pub get_proc_address_ctx: *mut c_void,
    }

    #[repr(C)]
    pub struct MpvOpenGlFbo {
        pub fbo: c_int,
        pub w: c_int,
        pub h: c_int,
        pub internal_format: c_int,
    }

    unsafe extern "C" {
        pub fn mpv_render_context_report_swap(ctx: *mut c_void);
        pub fn mpv_render_context_create(
            res: *mut *mut c_void,
            mpv: *mut c_void,
            params: *mut MpvRenderParam,
        ) -> c_int;
        pub fn mpv_render_context_set_update_callback(
            ctx: *mut c_void,
            callback: Option<unsafe extern "C" fn(cb_ctx: *mut c_void)>,
            callback_ctx: *mut c_void,
        );
        pub fn mpv_render_context_update(ctx: *mut c_void) -> u64;
        pub fn mpv_render_context_render(ctx: *mut c_void, params: *mut MpvRenderParam) -> c_int;
        pub fn mpv_render_context_free(ctx: *mut c_void);
    }
}
