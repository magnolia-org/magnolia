//! a native maximize button for the page's own title bar, and a mini player that keeps its shape.
//!
//! windows 11 only shows its snap layouts above something that calls itself a maximize button, which
//! the page can't. so an invisible window lies on top of the page's button. it takes the mouse there
//! and tells the page about it, which draws the button and maximizes the window.

use serde::{Deserialize, Serialize};
use std::cell::Cell;
use tauri::{Emitter, Window};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowExW, GetClientRect, GetWindowLongPtrW, GetWindowRect,
    RegisterClassExW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA, HTMAXBUTTON, HWND_TOP,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WINDOW_EX_STYLE, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_LEFT, WMSZ_RIGHT,
    WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_SIZING, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
};

const CLASS_NAME: PCWSTR = w!("MAGNOLIA_MAXIMIZE_BUTTON");
const MOUSE_EVENT: &str = "maximize-button-mouse";
const ASPECT_SUBCLASS_ID: usize = 1;

/// in physical pixels, from the top left of the page.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum MouseAction {
    Enter,
    Leave,
    Press,
    Click,
}

struct Mouse {
    actions: UnboundedSender<MouseAction>,
    is_inside: Cell<bool>,
    is_pressed: Cell<bool>,
}

/// puts the button over `area`, or away without one.
pub fn place_maximize_button(window: &Window, area: Option<Area>) -> tauri::Result<()> {
    let window = window.clone();
    // a window belongs to the thread that creates it
    window.clone().run_on_main_thread(move || {
        if let Err(e) = place(&window, area) {
            log::warn!("failed to place the maximize button: {e}");
        }
    })
}

fn place(window: &Window, area: Option<Area>) -> anyhow::Result<()> {
    let parent = window.hwnd()?;
    // SAFETY: both windows belong to this thread, and the button only lives as long as its parent
    unsafe {
        let existing = FindWindowExW(Some(parent), None, CLASS_NAME, None);
        let Some(Area { x, y, width, height }) = area else {
            if let Ok(button) = existing {
                let _ = ShowWindow(button, SW_HIDE);
            }
            return Ok(());
        };
        let button = existing.or_else(|_| create(window, parent))?;
        SetWindowPos(button, Some(HWND_TOP), x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
    }
    Ok(())
}

/// it never paints, so the page shows through. a layered or transparent window would do that too,
/// but the mouse would miss it.
unsafe fn create(window: &Window, parent: HWND) -> windows::core::Result<HWND> {
    let module = HINSTANCE(GetModuleHandleW(None)?.0);
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(handle_message),
        hInstance: module,
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    RegisterClassExW(&class);

    let style = WS_CHILD | WS_CLIPSIBLINGS;
    let button = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        CLASS_NAME,
        None,
        style,
        0,
        0,
        0,
        0,
        Some(parent),
        None,
        Some(module),
        None,
    )?;
    let mouse = Mouse { actions: report_to(window), is_inside: Cell::default(), is_pressed: Cell::default() };
    SetWindowLongPtrW(button, GWLP_USERDATA, Box::into_raw(Box::new(mouse)) as isize);
    Ok(button)
}

/// windows waits for the answer to each message, so the page is told from somewhere else.
fn report_to(window: &Window) -> UnboundedSender<MouseAction> {
    let (sender, mut actions) = unbounded_channel();
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(action) = actions.recv().await {
            if let Err(e) = window.emit(MOUSE_EVENT, action) {
                log::warn!("failed to report the maximize button's mouse: {e}");
            }
        }
    });
    sender
}

unsafe extern "system" fn handle_message(button: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let data = GetWindowLongPtrW(button, GWLP_USERDATA) as *mut Mouse;
    // it has no data yet while it is created
    let Some(mouse) = data.as_ref() else { return DefWindowProcW(button, message, wparam, lparam) };
    let report = |action| {
        let _ = mouse.actions.send(action);
    };

    match message {
        WM_NCHITTEST => return LRESULT(HTMAXBUTTON as isize),
        WM_NCMOUSEMOVE => {
            if !mouse.is_inside.replace(true) {
                notify_when_mouse_leaves(button);
                report(MouseAction::Enter);
            }
        }
        WM_NCMOUSELEAVE => {
            mouse.is_inside.set(false);
            mouse.is_pressed.set(false);
            report(MouseAction::Leave);
        }
        // the second press of a double click has a message of its own
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            mouse.is_pressed.set(true);
            report(MouseAction::Press);
        }
        WM_NCLBUTTONUP => {
            if mouse.is_pressed.replace(false) {
                report(MouseAction::Click);
            }
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(button, GWLP_USERDATA, 0);
            drop(Box::from_raw(data));
            return DefWindowProcW(button, message, wparam, lparam);
        }
        _ => return DefWindowProcW(button, message, wparam, lparam),
    }
    // windows would draw a button of its own for these
    LRESULT(0)
}

unsafe fn notify_when_mouse_leaves(button: HWND) {
    let mut request = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | TME_NONCLIENT,
        hwndTrack: button,
        dwHoverTime: 0,
    };
    if let Err(e) = TrackMouseEvent(&mut request) {
        log::warn!("the maximize button may stay highlighted: {e}");
    }
}

/// keeps the page `aspect` times as wide as it is high while the window is resized, none lets go of it.
pub fn keep_aspect(window: &Window, aspect: Option<f64>) -> tauri::Result<()> {
    let window = window.clone();
    // only the window's own thread can change how it handles messages
    window.clone().run_on_main_thread(move || {
        let Ok(handle) = window.hwnd() else { return };
        // SAFETY: the window belongs to this thread, and the aspect is passed by value
        let done = unsafe {
            match aspect {
                Some(aspect) => {
                    let data = aspect.to_bits() as usize;
                    SetWindowSubclass(handle, Some(handle_sizing), ASPECT_SUBCLASS_ID, data).as_bool()
                }
                None => {
                    // fails when nothing was kept, which is fine
                    let _ = RemoveWindowSubclass(handle, Some(handle_sizing), ASPECT_SUBCLASS_ID);
                    true
                }
            }
        };
        if !done {
            log::warn!("the mini player won't keep its shape while it is resized");
        }
    })
}

unsafe extern "system" fn handle_sizing(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    aspect: usize,
) -> LRESULT {
    match message {
        WM_SIZING => {
            let (mut outer, mut page) = (RECT::default(), RECT::default());
            if GetWindowRect(window, &mut outer).is_ok() && GetClientRect(window, &mut page).is_ok() {
                let frame = (width(&outer) - width(&page), height(&outer) - height(&page));
                let rect = &mut *(lparam.0 as *mut RECT);
                fit_to_aspect(rect, wparam.0 as u32, frame, f64::from_bits(aspect as u64));
                return LRESULT(1);
            }
        }
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(window, Some(handle_sizing), ASPECT_SUBCLASS_ID);
        }
        _ => {}
    }
    DefSubclassProc(window, message, wparam, lparam)
}

/// `frame` is how much wider and higher the window is than its page.
fn fit_to_aspect(rect: &mut RECT, edge: u32, frame: (i32, i32), aspect: f64) {
    let page_width = f64::from(width(rect) - frame.0);
    let page_height = f64::from(height(rect) - frame.1);
    let fitting_width = match edge {
        WMSZ_LEFT | WMSZ_RIGHT => page_width,
        WMSZ_TOP | WMSZ_BOTTOM => page_height * aspect,
        // a corner follows whichever way the mouse went further
        _ => page_width.max(page_height * aspect),
    };
    let new_width = fitting_width.round() as i32 + frame.0;
    let new_height = (fitting_width / aspect).round() as i32 + frame.1;

    // the left and top edges keep the bottom right corner, where the mini player opens on the screen
    if matches!(edge, WMSZ_LEFT | WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT) {
        rect.left = rect.right - new_width;
    } else {
        rect.right = rect.left + new_width;
    }
    if matches!(edge, WMSZ_LEFT | WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT) {
        rect.top = rect.bottom - new_height;
    } else {
        rect.bottom = rect.top + new_height;
    }
}

fn width(rect: &RECT) -> i32 {
    rect.right - rect.left
}

fn height(rect: &RECT) -> i32 {
    rect.bottom - rect.top
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f64 = 16.0 / 9.0;

    fn fitted(edge: u32, frame: (i32, i32), (left, top, right, bottom): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        let mut rect = RECT { left, top, right, bottom };
        fit_to_aspect(&mut rect, edge, frame, WIDE);
        (rect.left, rect.top, rect.right, rect.bottom)
    }

    #[test]
    fn the_other_side_follows_a_dragged_edge() {
        assert_eq!(fitted(WMSZ_RIGHT, (0, 0), (100, 100, 740, 370)), (100, 100, 740, 460));
        assert_eq!(fitted(WMSZ_BOTTOM, (0, 0), (100, 100, 580, 460)), (100, 100, 740, 460));
        assert_eq!(fitted(WMSZ_LEFT, (0, 0), (100, 190, 740, 460)), (100, 100, 740, 460));
        assert_eq!(fitted(WMSZ_TOP, (0, 0), (260, 100, 740, 460)), (100, 100, 740, 460));
    }

    #[test]
    fn a_corner_keeps_the_opposite_one() {
        assert_eq!(fitted(WMSZ_TOPLEFT, (0, 0), (100, 150, 740, 460)), (100, 100, 740, 460));
        assert_eq!(fitted(WMSZ_TOPRIGHT, (0, 0), (100, 100, 700, 460)), (100, 100, 740, 460));
        assert_eq!(fitted(WMSZ_BOTTOMLEFT, (0, 0), (150, 100, 740, 460)), (100, 100, 740, 460));
    }

    #[test]
    fn the_frame_is_not_part_of_the_shape() {
        assert_eq!(fitted(WMSZ_RIGHT, (16, 9), (0, 0, 656, 300)), (0, 0, 656, 369));
    }
}
