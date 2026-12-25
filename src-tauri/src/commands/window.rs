//! the app's window.

use tauri::Window;

#[cfg(target_os = "windows")]
use crate::platform::windows::Area;

/// turns the main window into the mini player's and back. it then keeps `aspect`, the width divided
/// by the height, and tiling window managers leave it alone.
#[tauri::command]
pub fn set_mini_player_window(active: bool, aspect: Option<f64>, window: Window) -> Result<(), String> {
    let aspect = aspect.filter(|aspect| active && aspect.is_finite() && *aspect > 0.0);
    #[cfg(target_os = "macos")]
    {
        crate::platform::macos::set_floating(&window, active, aspect).map_err(|e| e.to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = aspect;
        crate::platform::linux::mark_mini_player(&window, active).map_err(|e| e.to_string())
    }
    #[cfg(target_os = "windows")]
    {
        crate::platform::windows::keep_aspect(&window, aspect).map_err(|e| e.to_string())
    }
}

/// only macos has them.
#[tauri::command]
pub fn set_traffic_lights_visible(visible: bool, window: Window) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return crate::platform::macos::set_traffic_lights_visible(&window, visible).map_err(|e| e.to_string());
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (visible, window);
        Ok(())
    }
}

/// tells windows where the page draws its maximize button, none while the title bar is hidden.
#[cfg(target_os = "windows")]
#[tauri::command]
pub fn place_maximize_button(area: Option<Area>, window: Window) -> Result<(), String> {
    crate::platform::windows::place_maximize_button(&window, area).map_err(|e| e.to_string())
}
