use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use tauri::AppHandle;

use super::event_loop::EventLoop;
use super::ffi::*;
use super::property::read_text;
use super::surface::{NativeWindow, VideoSurface};

/// how videos are played, wherever they are drawn.
pub(super) const OPTIONS: &[(&str, &str)] = &[
    ("osc", "no"),
    ("osd-level", "0"),
    ("demuxer-lavf-o", "reconnect=1,reconnect_streamed=1"),
    // reading far ahead is what keeps the torrent downloading ahead of playback. what was already
    // played stays in memory for a while, so short jumps back don't open the stream again
    ("cache", "yes"),
    ("demuxer-max-bytes", "256MiB"),
    ("demuxer-max-back-bytes", "64MiB"),
    ("demuxer-readahead-secs", "600"),
    // a torrent arrives in whole pieces, so playing the first one right away would soon freeze
    // until the next is there. this also holds for seeks to a part that isn't loaded yet
    ("cache-pause-initial", "yes"),
    ("cache-pause-wait", "5"),
    // closing the file at its end would leave a hole in the window
    ("keep-open", "yes"),
    // the page decides which subtitles are shown
    ("sub-auto", "no"),
];

/// ads in subtitles that are part of the video. those in files are found more thoroughly by
/// `magnolia_core::subtitles`. a comma would start the next pattern, and lines break with "\N".
const SUBTITLE_ADS: &str = concat!(
    r"open[^a-z0-9]*subtitles,osdb\.link,(^|[^a-z0-9]|[\\]n)yts[^a-z0-9]+(mx|am|lt|ag|bz)([^a-z0-9]|$),",
    r"(^|[^a-z]|[\\]n)yify([^a-z]|$),addic7ed,podnapisi,advertise your product or brand,",
    r"support us and become (a )?vip",
);

/// the subtitles look like the rest of the app without the font being installed.
const SUBTITLE_FONT: &str = "Geist";
const SUBTITLE_FONT_FILES: &[(&str, &[u8])] = &[
    ("Geist-Regular.ttf", include_bytes!("../../resources/fonts/Geist-Regular.ttf")),
    ("Geist-Bold.ttf", include_bytes!("../../resources/fonts/Geist-Bold.ttf")),
];

pub struct MpvHandle {
    // fields are dropped in this order, and everything here needs the context
    event_loop: Option<EventLoop>,
    /// none where mpv draws into a gtk widget
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    surface: Option<VideoSurface>,
    context: Context,
}

pub(super) struct Context(pub *mut c_void);

// SAFETY: mpv's functions can be called from any thread
unsafe impl Send for Context {}

impl Drop for Context {
    fn drop(&mut self) {
        unsafe { mpv_destroy(self.0) };
    }
}

impl MpvHandle {
    /// starts mpv inside `target`, or for drawing into a widget when there is none. has to run on
    /// the main thread.
    pub fn new(target: Option<NativeWindow>, data_dir: &Path) -> Result<Self, String> {
        // mpv refuses to start when numbers could be written with a comma
        #[cfg(unix)]
        unsafe {
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        }
        #[cfg(target_os = "macos")]
        point_vulkan_at_bundled_driver();

        let context = Context(unsafe { mpv_create() });
        if context.0.is_null() {
            return Err("mpv couldn't be created".to_string());
        }
        for (name, value) in OPTIONS {
            set_option(context.0, name, value)?;
        }
        set_option(context.0, "hwdec", &hardware_decoding(target.is_none()))?;
        // passes hdr on to the display. "auto" waits for the display to be in hdr mode, which an
        // embedded player is never told
        #[cfg(target_os = "macos")]
        set_option(context.0, "target-colorspace-hint", "yes")?;
        if target.is_none() {
            set_option(context.0, "vo", "libmpv")?;
        }
        // regex.h doesn't exist on windows, where mpv may have a javascript engine instead
        let filters = ["sub-filter-regex", "sub-filter-jsre"];
        if !filters.iter().any(|filter| set_option(context.0, filter, SUBTITLE_ADS).is_ok()) {
            log::info!("this mpv can't filter ads out of embedded subtitles");
        }
        match write_subtitle_fonts(data_dir) {
            Ok(dir) => {
                set_option(context.0, "sub-fonts-dir", &dir)?;
                set_option(context.0, "sub-font", SUBTITLE_FONT)?;
            }
            Err(e) => log::warn!("failed to save the subtitle fonts: {e}"),
        }

        check(unsafe { mpv_initialize(context.0) }).map_err(|e| format!("mpv couldn't start: {e}"))?;
        let surface = target.map(|target| VideoSurface::attach(context.0, &target)).transpose()?;
        Ok(Self { event_loop: None, surface, context })
    }

    /// starts telling the page about everything that happens.
    pub fn start_events(&mut self, app: AppHandle) -> Result<(), String> {
        let client = unsafe { mpv_create_client(self.context.0, c"events".as_ptr()) };
        if client.is_null() {
            return Err("mpv couldn't create a client for its events".to_string());
        }
        self.event_loop = Some(EventLoop::start(client, app).map_err(|e| e.to_string())?);
        Ok(())
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        run_command(self.context.0, args)
    }

    pub fn set_option(&self, name: &str, value: &str) -> Result<(), String> {
        set_option(self.context.0, name, value)
    }

    /// none when mpv has no value for it right now.
    pub fn property(&self, name: &str) -> Option<String> {
        let name = to_c_string(name).ok()?;
        unsafe {
            let value = mpv_get_property_string(self.context.0, name.as_ptr());
            if value.is_null() {
                return None;
            }
            let text = read_text(value);
            mpv_free(value.cast());
            Some(text)
        }
    }

    /// `width` and `height` are in physical pixels.
    #[cfg(not(target_os = "macos"))]
    pub fn resize(&self, width: u32, height: u32) {
        if let Some(surface) = &self.surface {
            surface.resize(width, height);
        }
    }

    #[cfg(target_os = "linux")]
    pub fn context(&self) -> *mut c_void {
        self.context.0
    }
}

pub(super) fn run_command(context: *mut c_void, args: &[&str]) -> Result<(), String> {
    let args = args.iter().map(|arg| to_c_string(arg)).collect::<Result<Vec<_>, _>>()?;
    let mut pointers: Vec<*const c_char> = args.iter().map(|arg| arg.as_ptr()).collect();
    pointers.push(std::ptr::null());
    check(unsafe { mpv_command(context, pointers.as_ptr()) })
}

pub(super) fn set_option(context: *mut c_void, name: &str, value: &str) -> Result<(), String> {
    let (c_name, c_value) = (to_c_string(name)?, to_c_string(value)?);
    check(unsafe { mpv_set_option_string(context, c_name.as_ptr(), c_value.as_ptr()) })
        .map_err(|e| format!("{name}={value}: {e}"))
}

fn to_c_string(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| "text for mpv can't contain null bytes".to_string())
}

pub(super) fn check(result: c_int) -> Result<(), String> {
    if result >= 0 {
        Ok(())
    } else {
        Err(unsafe { read_text(mpv_error_string(result)) })
    }
}

#[cfg(target_os = "linux")]
fn hardware_decoding(draws_into_widget: bool) -> String {
    // the bundled ffmpeg crashed inside nvidia's decoders on some drivers, so only the one that is
    // known to work is used
    let default = if draws_into_widget { "nvdec-copy" } else { "no" };
    std::env::var("MAGNOLIA_HWDEC").unwrap_or_else(|_| default.to_string())
}

#[cfg(target_os = "macos")]
fn hardware_decoding(_draws_into_widget: bool) -> String {
    // "auto" tries vulkan first, which can't decode on a mac and logs an error for every video
    "videotoolbox".to_string()
}

#[cfg(target_os = "windows")]
fn hardware_decoding(_draws_into_widget: bool) -> String {
    "auto".to_string()
}

fn write_subtitle_fonts(data_dir: &Path) -> std::io::Result<String> {
    let dir = data_dir.join("fonts");
    std::fs::create_dir_all(&dir)?;
    for (name, content) in SUBTITLE_FONT_FILES {
        let path = dir.join(name);
        if std::fs::metadata(&path).map_or(true, |saved| saved.len() != content.len() as u64) {
            std::fs::write(&path, content)?;
        }
    }
    Ok(dir.to_string_lossy().into_owned())
}

/// the vulkan loader doesn't look for drivers inside the app by itself.
#[cfg(target_os = "macos")]
fn point_vulkan_at_bundled_driver() {
    if std::env::var_os("VK_DRIVER_FILES").is_some() || std::env::var_os("VK_ICD_FILENAMES").is_some() {
        return;
    }
    let Ok(executable) = std::env::current_exe() else { return };
    if let Some(driver) = bundled_vulkan_driver(&executable) {
        std::env::set_var("VK_DRIVER_FILES", &driver);
        std::env::set_var("VK_ICD_FILENAMES", &driver);
    }
}

#[cfg(target_os = "macos")]
fn bundled_vulkan_driver(executable: &Path) -> Option<std::path::PathBuf> {
    let contents = executable.parent()?.parent()?;
    let driver = contents.join("Resources/vulkan/icd.d/MoltenVK_icd.json");
    driver.exists().then_some(driver)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn finds_the_vulkan_driver_next_to_the_executable() {
        let app = tempfile::tempdir().unwrap();
        let executable = app.path().join("Contents/MacOS/magnolia");
        let driver = app.path().join("Contents/Resources/vulkan/icd.d/MoltenVK_icd.json");
        for file in [&executable, &driver] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }

        assert_eq!(bundled_vulkan_driver(&executable), Some(driver));
    }

    #[test]
    fn has_no_vulkan_driver_outside_of_an_app() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(bundled_vulkan_driver(&folder.path().join("target/debug/magnolia")), None);
    }

    // needs the libraries next to the app, see CLAUDE.md
    #[test]
    #[cfg(target_os = "macos")]
    fn the_bundled_mpv_filters_ads() {
        unsafe { libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr()) };
        let context = Context(unsafe { mpv_create() });
        assert_eq!(set_option(context.0, "sub-filter-regex", SUBTITLE_ADS), Ok(()));
    }
}
