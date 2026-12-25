//! a native maximize button for the page's own title bar.
//!
//! windows 11 only shows its snap layouts above something that calls itself a maximize button, which
//! the page can't. so an invisible window lies on top of the page's button. it takes the mouse there
//! and tells the page about it, which draws the button and maximizes the window.

use serde::{Deserialize, Serialize};
use std::cell::Cell;
use tauri::{Emitter, Window};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowExW, GetWindowLongPtrW, RegisterClassExW, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, GWLP_USERDATA, HTMAXBUTTON, HWND_TOP, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    WINDOW_EX_STYLE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
    WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
};

const CLASS_NAME: PCWSTR = w!("MAGNOLIA_MAXIMIZE_BUTTON");
const MOUSE_EVENT: &str = "maximize-button-mouse";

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
