use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::ui_locale::{text, NativeText};

pub(crate) const THIRD_PARTY_NOTICES_LABEL: &str = "third-party-notices";
const THIRD_PARTY_NOTICES_PAGE: &str = "third-party-notices.html";
const WINDOW_WIDTH: f64 = 760.0;
const WINDOW_HEIGHT: f64 = 640.0;
const WINDOW_MIN_WIDTH: f64 = 480.0;
const WINDOW_MIN_HEIGHT: f64 = 360.0;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn show_third_party_notices(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(err) = show_or_create_window(&app) {
            log::warn!("[third-party-notices] failed to open the window: {err}");
        }
    });
}

#[tauri::command]
pub async fn open_third_party_notices(app: AppHandle) -> Result<(), String> {
    show_or_create_window(&app).map_err(|err| err.to_string())
}

pub(crate) fn refresh_window_title(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(THIRD_PARTY_NOTICES_LABEL) {
        let _ = window.set_title(text(NativeText::ThirdPartyLicenses));
    }
}

fn show_or_create_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(THIRD_PARTY_NOTICES_LABEL) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    let window = WebviewWindowBuilder::new(
        app,
        THIRD_PARTY_NOTICES_LABEL,
        WebviewUrl::App(THIRD_PARTY_NOTICES_PAGE.into()),
    )
    .title(text(NativeText::ThirdPartyLicenses))
    .inner_size(WINDOW_WIDTH, WINDOW_HEIGHT)
    .min_inner_size(WINDOW_MIN_WIDTH, WINDOW_MIN_HEIGHT)
    .resizable(true)
    .center()
    .visible(true)
    .build()?;
    window.set_focus()
}
