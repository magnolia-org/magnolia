//! the native window: its traffic lights and how it is resized.

use objc2::msg_send;
use objc2_app_kit::{NSWindow, NSWindowButton};
use objc2_foundation::{NSSize, NSString};
use tauri::Window;

/// where the traffic lights sit, the same as `trafficLightPosition` in tauri.macos.conf.json.
const TRAFFIC_LIGHT_INSET: (f64, f64) = (15.0, 26.0);

/// the buttons float over the page, so they have to go when the video should have the window to
/// itself.
pub fn set_traffic_lights_visible(window: &Window, visible: bool) -> tauri::Result<()> {
    with_ns_window(window, move |window| {
        for button in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
            if let Some(button) = window.standardWindowButton(button) {
                button.setHidden(!visible);
            }
        }
        if visible {
            // appkit puts them back in its own corner, and tauri only corrects that when the page
            // redraws, which it rarely does above a video
            inset_traffic_lights(window);
        }
    })
}

/// `aspect` is kept while resizing, none lets go of it. a floating window is left alone by tiling
/// window managers.
pub fn set_floating(window: &Window, is_floating: bool, aspect: Option<f64>) -> tauri::Result<()> {
    with_ns_window(window, move |window| {
        match aspect {
            Some(aspect) => window.setContentAspectRatio(NSSize::new(aspect * 1000.0, 1000.0)),
            // setting resize increments is how appkit drops an aspect ratio
            None => window.setContentResizeIncrements(NSSize::new(1.0, 1.0)),
        }
        // yabai and aerospace only tile windows whose accessibility subrole is the standard one.
        // nil puts appkit's own answer back.
        let subrole = is_floating.then(|| NSString::from_str("AXFloatingWindow"));
        // SAFETY: the method takes a string or nil, which is what it gets
        let _: () = unsafe { msg_send![window, setAccessibilitySubrole: subrole.as_deref()] };
    })
}

/// appkit may only be used on the main thread.
fn with_ns_window(window: &Window, change: impl FnOnce(&NSWindow) + Send + 'static) -> tauri::Result<()> {
    let window = window.clone();
    window.clone().run_on_main_thread(move || {
        if let Ok(ns_window) = window.ns_window() {
            // SAFETY: this is the live window of `window`, which outlives the call
            change(unsafe { &*ns_window.cast::<NSWindow>() });
        }
    })
}

/// does what tao does when it draws the window.
fn inset_traffic_lights(window: &NSWindow) {
    let (x, y) = TRAFFIC_LIGHT_INSET;

    let (Some(close), Some(miniaturize), Some(zoom)) = (
        window.standardWindowButton(NSWindowButton::CloseButton),
        window.standardWindowButton(NSWindowButton::MiniaturizeButton),
        window.standardWindowButton(NSWindowButton::ZoomButton),
    ) else {
        return;
    };

    // the close button sits in the title bar, which sits in this
    let Some(title_bar_container) = (unsafe { close.superview().and_then(|title_bar| title_bar.superview()) }) else {
        return;
    };

    let close_rect = close.frame();
    let title_bar_frame_height = close_rect.size.height + y;
    let mut title_bar_rect = title_bar_container.frame();
    title_bar_rect.size.height = title_bar_frame_height;
    title_bar_rect.origin.y = window.frame().size.height - title_bar_frame_height;
    title_bar_container.setFrame(title_bar_rect);

    let space_between = miniaturize.frame().origin.x - close_rect.origin.x;
    for (i, button) in [close, miniaturize, zoom].into_iter().enumerate() {
        let mut origin = button.frame().origin;
        origin.x = x + (i as f64 * space_between);
        button.setFrameOrigin(origin);
    }
}
