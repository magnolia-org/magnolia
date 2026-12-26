//! a subsurface below the window that mpv draws into with vulkan.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtk::glib;
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry, wl_subcompositor::WlSubcompositor,
    wl_subsurface::WlSubsurface, wl_surface::WlSurface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::wp::color_management::v1::client::wp_color_manager_v1::WpColorManagerV1;
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};

use super::ffi::embed::{mpv_vk_embed_resize, mpv_vk_embed_set, MpvVkEmbed};
use super::ffi::{mpv_set_property_async, MPV_FORMAT_STRING};
use super::handle::set_option;
use super::hdr_wayland::DisplayColors;
use super::vulkan;

/// how often to look for news about the display, which gtk receives without telling us.
const DISPLAY_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// the window mpv draws into, both pointers belong to gtk.
#[derive(Debug, Clone, Copy)]
pub struct NativeWindow {
    pub surface: *mut c_void,
    pub display: *mut c_void,
}

impl NativeWindow {
    /// without a gpu for it, the opengl widget takes over.
    pub fn is_supported(&self) -> bool {
        match std::env::var("MAGNOLIA_VIDEO_RENDER").as_deref() {
            Ok("vulkan") => vulkan::can_present(self.display, true),
            Ok("gl" | "sw") => false,
            _ => vulkan::can_present(self.display, false),
        }
    }
}

/// none once mpv is gone.
type MpvPointer = Arc<Mutex<Option<usize>>>;

pub struct VideoSurface {
    surface: WlSurface,
    subsurface: WlSubsurface,
    viewport: WpViewport,
    connection: Connection,
    mpv: MpvPointer,
    // mpv holds a pointer to it
    _pointers: Box<SurfacePointers>,
}

struct SurfacePointers {
    display: *mut c_void,
    surface: *mut c_void,
}

// SAFETY: the pointers are only handed to vulkan, which may use them on any thread
unsafe impl Send for VideoSurface {}

impl VideoSurface {
    /// `mpv` has to be initialized. only works on the main thread.
    pub fn attach(mpv: *mut c_void, target: &NativeWindow) -> Result<Self, String> {
        let error = |e: &dyn std::fmt::Display| format!("wayland can't show the player: {e}");
        // SAFETY: gtk keeps both for as long as the app runs
        let connection = Connection::from_backend(unsafe { Backend::from_foreign_display(target.display.cast()) });
        let window = unsafe { ObjectId::from_ptr(WlSurface::interface(), target.surface.cast()) };
        let window = window.map_err(|e| error(&e))?;
        let window = WlSurface::from_id(&connection, window).map_err(|e| error(&e))?;

        let (globals, mut events) = registry_queue_init::<State>(&connection).map_err(|e| error(&e))?;
        let queue = events.handle();
        let compositor: WlCompositor = globals.bind(&queue, 1..=6, ()).map_err(|e| error(&e))?;
        let subcompositor: WlSubcompositor = globals.bind(&queue, 1..=1, ()).map_err(|e| error(&e))?;
        let viewporter: WpViewporter = globals.bind(&queue, 1..=1, ()).map_err(|e| error(&e))?;
        let color_manager: Option<WpColorManagerV1> = globals.bind(&queue, 1..=1, ()).ok();

        let surface = compositor.create_surface(&queue, ());
        let subsurface = subcompositor.get_subsurface(&surface, &window, &queue, ());
        subsurface.place_below(&window);
        // mpv shows its frames whenever they are ready, not with those of the page
        subsurface.set_desync();
        // clicks go to the page
        let nothing = compositor.create_region(&queue, ());
        surface.set_input_region(Some(&nothing));
        nothing.destroy();
        let viewport = viewporter.get_viewport(&surface, &queue, ());

        let pointers =
            Box::new(SurfacePointers { display: target.display, surface: surface.id().as_ptr().cast() });
        let embed = MpvVkEmbed {
            data: (&raw const *pointers).cast_mut().cast(),
            surface_extension: c"VK_KHR_wayland_surface".as_ptr(),
            create_surface,
            presented: None,
        };
        unsafe { mpv_vk_embed_set(&embed) };
        set_option(mpv, "gpu-api", "vulkan")?;
        set_option(mpv, "gpu-context", "embedvk")?;
        set_option(mpv, "gpu-sw", "yes")?;
        set_option(mpv, "target-colorspace-hint", "no")?;
        set_option(mpv, "vo", "gpu-next")?;

        let mpv = Arc::new(Mutex::new(Some(mpv as usize)));
        let mut state = State { mpv: mpv.clone(), hdr: false, colors: DisplayColors::default() };
        if let Some(manager) = &color_manager {
            // its features arrive first
            events.roundtrip(&mut state).map_err(|e| error(&e))?;
            state.colors.follow(manager, &surface, &queue);
            state.colors.ask(&queue);
            watch_display(events, state);
        }
        let _ = connection.flush();
        Ok(Self { surface, subsurface, viewport, connection, mpv, _pointers: pointers })
    }

    /// `width` and `height` are in physical pixels.
    pub fn resize(&self, width: u32, height: u32, scale: f64) {
        let logical = |size: u32| ((f64::from(size) / scale).round() as i32).max(1);
        // takes effect with the next frame, which mpv draws right away
        self.viewport.set_destination(logical(width), logical(height));
        let _ = self.connection.flush();
        unsafe { mpv_vk_embed_resize(width as i32, height as i32) };
    }
}

impl Drop for VideoSurface {
    fn drop(&mut self) {
        if let Ok(mut mpv) = self.mpv.lock() {
            *mpv = None;
        }
        unsafe { mpv_vk_embed_set(std::ptr::null()) };
        self.viewport.destroy();
        self.subsurface.destroy();
        self.surface.destroy();
        let _ = self.connection.flush();
    }
}

unsafe extern "C" fn create_surface(
    data: *mut c_void,
    instance: *mut c_void,
    get_proc_addr: *mut c_void,
    surface: *mut u64,
) -> bool {
    let pointers = &*data.cast::<SurfacePointers>();
    match vulkan::create_surface(instance, get_proc_addr, pointers.display, pointers.surface) {
        Ok(created) => {
            *surface = ash::vk::Handle::as_raw(created);
            true
        }
        Err(e) => {
            log::error!("vulkan couldn't create a surface: {e}");
            false
        }
    }
}

/// gtk reads the events of the whole connection, ours then wait in our queue.
fn watch_display(events: EventQueue<State>, state: State) {
    let watched = RefCell::new((events, state));
    glib::timeout_add_local(DISPLAY_CHECK_INTERVAL, move || {
        let (events, state) = &mut *watched.borrow_mut();
        let is_playing = state.mpv.lock().is_ok_and(|mpv| mpv.is_some());
        if !is_playing || events.dispatch_pending(state).is_err() {
            return glib::ControlFlow::Break;
        }
        let _ = events.flush();
        glib::ControlFlow::Continue
    });
}

pub struct State {
    mpv: MpvPointer,
    hdr: bool,
    pub colors: DisplayColors,
}

impl State {
    /// mpv makes hdr videos look right on normal displays itself, unless the display can do better.
    pub fn show_hdr(&mut self, hdr: bool) {
        if hdr == self.hdr {
            return;
        }
        self.hdr = hdr;
        log::info!("the display {} hdr", if hdr { "shows" } else { "doesn't show" });
        let Ok(mpv) = self.mpv.lock() else { return };
        let Some(mpv) = *mpv else { return };
        // mpv copies the value. waiting for it would block the page
        let mut value = if hdr { c"yes" } else { c"no" }.as_ptr();
        let name = c"target-colorspace-hint".as_ptr();
        unsafe { mpv_set_property_async(mpv as *mut c_void, 0, name, MPV_FORMAT_STRING, (&raw mut value).cast()) };
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: WlCompositor);
delegate_noop!(State: WlSubcompositor);
delegate_noop!(State: WlSubsurface);
delegate_noop!(State: WlRegion);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: ignore WlSurface);
