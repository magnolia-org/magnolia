//! puts the player into the main window.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::WebviewWindow;
#[cfg(not(target_os = "windows"))]
use tauri::WindowEvent;

#[cfg(target_os = "macos")]
use super::surface::VideoSurface;
use super::surface::NativeWindow;
use super::{MpvHandle, SharedMpv};

/// starts mpv behind the page of `window`, and keeps it as large as the window.
pub fn embed(window: &WebviewWindow, data_dir: &Path) -> Result<SharedMpv, String> {
    let target = native_window(window)?;
    #[cfg(target_os = "linux")]
    let draws_into_widget = target.is_none();
    let mpv = MpvHandle::new(target, data_dir)?;
    #[cfg(target_os = "linux")]
    if draws_into_widget {
        super::gtk_video::install(window, mpv.context())?;
    }

    let mpv = Arc::new(Mutex::new(mpv));
    follow_size(window, &mpv);
    mpv.lock().map_err(|e| e.to_string())?.start_events(tauri::Manager::app_handle(window).clone())?;
    Ok(mpv)
}

#[cfg(target_os = "macos")]
fn native_window(window: &WebviewWindow) -> Result<Option<NativeWindow>, String> {
    match window.window_handle().map_err(|e| e.to_string())?.as_raw() {
        RawWindowHandle::AppKit(handle) => Ok(Some(NativeWindow { view: handle.ns_view.as_ptr() })),
        other => Err(format!("mpv can't draw into {other:?}")),
    }
}

#[cfg(target_os = "windows")]
fn native_window(window: &WebviewWindow) -> Result<Option<NativeWindow>, String> {
    match window.window_handle().map_err(|e| e.to_string())?.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(Some(NativeWindow { hwnd: handle.hwnd.get() })),
        other => Err(format!("mpv can't draw into {other:?}")),
    }
}

/// none under x11 and without a gpu for vulkan, where a gtk widget is used instead.
#[cfg(target_os = "linux")]
fn native_window(window: &WebviewWindow) -> Result<Option<NativeWindow>, String> {
    use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    let display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
    match (window.window_handle().map_err(|e| e.to_string())?.as_raw(), display) {
        (RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_), _) => Ok(None),
        (RawWindowHandle::Wayland(handle), RawDisplayHandle::Wayland(display)) => {
            let target = NativeWindow { surface: handle.surface.as_ptr(), display: display.display.as_ptr() };
            Ok(target.is_supported().then_some(target))
        }
        (other, _) => Err(format!("mpv can't draw into {other:?}")),
    }
}

#[cfg(target_os = "macos")]
fn follow_size(window: &WebviewWindow, _mpv: &SharedMpv) {
    let sync = |window: &WebviewWindow| {
        if let Ok(view) = window.ns_view() {
            VideoSurface::sync(view);
        }
    };
    sync(window);
    let resized = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
            let window = resized.clone();
            let _ = resized.run_on_main_thread(move || sync(&window));
        }
    });
}

/// mpv's window follows the size of its parent by itself.
#[cfg(target_os = "windows")]
fn follow_size(_window: &WebviewWindow, _mpv: &SharedMpv) {}

#[cfg(target_os = "linux")]
fn follow_size(window: &WebviewWindow, mpv: &SharedMpv) {
    if let (Ok(size), Ok(scale), Ok(mpv)) = (window.inner_size(), window.scale_factor(), mpv.lock()) {
        mpv.resize(size.width.max(1), size.height.max(1), scale);
    }
    let mpv = mpv.clone();
    let resized = window.clone();
    window.on_window_event(move |event| {
        let (size, scale) = match event {
            WindowEvent::Resized(size) => (size, resized.scale_factor().unwrap_or(1.0)),
            WindowEvent::ScaleFactorChanged { new_inner_size, scale_factor, .. } => (new_inner_size, *scale_factor),
            _ => return,
        };
        if let Ok(mpv) = mpv.lock() {
            mpv.resize(size.width.max(1), size.height.max(1), scale);
        }
    });
}
