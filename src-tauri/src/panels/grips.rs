use tauri::AppHandle;

#[cfg(target_os = "macos")]
use super::pull::Grip;
#[cfg(target_os = "macos")]
use super::resize_macos::{end_pull, follow_pull, start_pull};

#[tauri::command]
pub fn start_panel_resize(app: AppHandle, right: i8, down: i8) {
    #[cfg(target_os = "macos")]
    start_pull(&app, Grip::new(right, down));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, right, down);
}

#[tauri::command]
pub fn follow_panel_resize(app: AppHandle) {
    #[cfg(target_os = "macos")]
    follow_pull(&app);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

#[tauri::command]
pub fn end_panel_resize() {
    #[cfg(target_os = "macos")]
    end_pull();
}
