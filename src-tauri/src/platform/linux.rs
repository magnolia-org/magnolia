//! workarounds for gtk, webkitgtk and graphics drivers.

use std::env;
use std::ffi::{c_char, c_void, CStr, OsString};
use std::process::Command;
use std::sync::Mutex;
use tauri::Window;
use webkit2gtk::glib::translate::ToGlibPtr;
use webkit2gtk::WebViewExt;

/// has to run before gtk starts.
pub fn prepare_environment() {
    // nvidia's wayland driver turns on explicit sync for the window's surface. once gtk or mpv then
    // draw anything but a dmabuf there, the compositor ends the connection and gdk the app.
    set_default("__NV_DISABLE_EXPLICIT_SYNC");

    // webkitgtk's dmabuf renderer gets its buffers from gbm, which fails on nvidia under x11 and
    // leaves the window black. the older renderer loses parts of a transparent page. the dmabuf one
    // backed by shared memory works everywhere.
    if is_x11_session() && env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        set_default("WEBKIT_DMABUF_RENDERER_FORCE_SHM");
    }
}

fn set_default(name: &str) {
    if env::var_os(name).is_none() {
        env::set_var(name, "1");
    }
}

/// an appimage points its programs at the libraries it brings along. other programs would load them
/// too and break, so they get the environment the appimage was started with.
pub fn leave_appimage(command: &mut Command) {
    let Ok(folder) = env::var("APPDIR") else { return };
    for name in ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME", "PYTHONHOME", "PYTHONDONTWRITEBYTECODE"] {
        command.env_remove(name);
    }
    for (name, value) in env::vars_os() {
        match without_folder(&value.to_string_lossy(), &folder) {
            Some(rest) if rest.is_empty() => command.env_remove(name),
            Some(rest) => command.env(name, OsString::from(rest)),
            None => continue,
        };
    }
}

/// a list of paths without those inside of `folder`, or none if there are none.
fn without_folder(paths: &str, folder: &str) -> Option<String> {
    if folder.is_empty() || !paths.contains(folder) {
        return None;
    }
    let outside = paths.split(':').filter(|path| !path.is_empty() && !path.starts_with(folder));
    Some(outside.collect::<Vec<_>>().join(":"))
}

/// mirrors gdk's choice: wayland wins whenever it can be reached, unless GDK_BACKEND puts x11 first.
fn is_x11_session() -> bool {
    if let Ok(backends) = env::var("GDK_BACKEND") {
        if let Some(first) = backends.split(',').map(str::trim).find(|b| !b.is_empty() && *b != "*") {
            return first == "x11";
        }
    }
    let wayland = env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    !wayland && env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
}

/// lets the page draw as fast as the display. webkit only offers this switch at runtime, and only in
/// newer versions, so its functions are looked up by name.
pub fn disable_webkit_60fps_cap(webview: &webkit2gtk::WebView) {
    type GetAllFeatures = unsafe extern "C" fn() -> *mut c_void;
    type FeatureListGetLength = unsafe extern "C" fn(*mut c_void) -> usize;
    type FeatureListGet = unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void;
    type FeatureListUnref = unsafe extern "C" fn(*mut c_void);
    type FeatureGetIdentifier = unsafe extern "C" fn(*mut c_void) -> *const c_char;
    type SetFeatureEnabled = unsafe extern "C" fn(*mut c_void, *mut c_void, i32);

    unsafe fn lookup<T>(name: &CStr) -> Option<T> {
        let ptr = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        if ptr.is_null() {
            None
        } else {
            Some(std::mem::transmute_copy(&ptr))
        }
    }

    let Some(settings) = WebViewExt::settings(webview) else {
        return;
    };
    let settings_ptr: *mut webkit2gtk::ffi::WebKitSettings = settings.to_glib_none().0;

    unsafe {
        let (
            Some(get_all_features),
            Some(list_get_length),
            Some(list_get),
            Some(list_unref),
            Some(get_identifier),
            Some(set_feature_enabled),
        ) = (
            lookup::<GetAllFeatures>(c"webkit_settings_get_all_features"),
            lookup::<FeatureListGetLength>(c"webkit_feature_list_get_length"),
            lookup::<FeatureListGet>(c"webkit_feature_list_get"),
            lookup::<FeatureListUnref>(c"webkit_feature_list_unref"),
            lookup::<FeatureGetIdentifier>(c"webkit_feature_get_identifier"),
            lookup::<SetFeatureEnabled>(c"webkit_settings_set_feature_enabled"),
        )
        else {
            return;
        };

        let features = get_all_features();
        if features.is_null() {
            return;
        }
        for i in 0..list_get_length(features) {
            let feature = list_get(features, i);
            let identifier = get_identifier(feature);
            if !identifier.is_null()
                && CStr::from_ptr(identifier).to_bytes() == b"PreferPageRenderingUpdatesNear60FPSEnabled"
            {
                set_feature_enabled(settings_ptr.cast(), feature, 0);
                log::info!("disabled webkit's 60fps rendering cap");
            }
        }
        list_unref(features);
    }
}

const MINI_PLAYER_TITLE: &str = "Magnolia Mini Player";
static TITLE_BEFORE_MINI_PLAYER: Mutex<Option<String>> = Mutex::new(None);

/// a window can't be marked as floating here, but rules of window managers can match its title.
pub fn mark_mini_player(window: &Window, active: bool) -> tauri::Result<()> {
    let Ok(mut title_before) = TITLE_BEFORE_MINI_PLAYER.lock() else { return Ok(()) };
    if active {
        if title_before.is_none() {
            *title_before = Some(window.title()?);
        }
        window.set_title(MINI_PLAYER_TITLE)
    } else if let Some(title) = title_before.take() {
        window.set_title(&title)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_programs_get_no_paths_of_the_appimage() {
        let folder = "/tmp/.mount_MagnolAb12";
        let clean = |paths| without_folder(paths, folder);
        assert_eq!(clean("/tmp/.mount_MagnolAb12/usr/lib/:/tmp/.mount_MagnolAb12/lib/:").as_deref(), Some(""));
        assert_eq!(clean("/tmp/.mount_MagnolAb12/usr/bin/:/usr/bin:/bin").as_deref(), Some("/usr/bin:/bin"));
        assert_eq!(clean("/usr/bin:/bin"), None);
    }
}
