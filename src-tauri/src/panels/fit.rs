use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow};

use super::scale::ScaleRule;
use super::sizes::{constrain, PanelConstraints};
use super::{
    CONTROL_CONSTRAINTS, CONTROL_HEIGHT, CONTROL_LABEL, CONTROL_SCALE, SESSION_LABEL, SESSION_SCALE,
};

static APPLIED: OnceLock<Mutex<HashMap<String, f64>>> = OnceLock::new();

fn applied() -> &'static Mutex<HashMap<String, f64>> {
    APPLIED.get_or_init(|| Mutex::new(HashMap::new()))
}

fn scale_rule(label: &str) -> Option<ScaleRule> {
    match label {
        CONTROL_LABEL => Some(CONTROL_SCALE),
        SESSION_LABEL => Some(SESSION_SCALE),
        _ => None,
    }
}

fn control_constraints(height: f64) -> PanelConstraints {
    PanelConstraints {
        min_height: height,
        max_height: Some(height),
        ..CONTROL_CONSTRAINTS
    }
}

fn zoom(window: &WebviewWindow, scale: f64) {
    if let Err(err) = window.set_zoom(scale) {
        eprintln!("[panels] could not scale '{}': {err}", window.label());
    }
}

fn fit_control_height(window: &WebviewWindow, width: f64, height: f64, scale: f64, rescaled: bool) {
    let fitted = (CONTROL_HEIGHT * scale).round();
    if rescaled {
        constrain(window, &control_constraints(fitted));
    }
    if (height - fitted).abs() < 1.0 {
        return;
    }
    if let Err(err) = window.set_size(LogicalSize::new(width, fitted)) {
        eprintln!("[panels] could not fit the height of the control bar: {err}");
    }
}

pub fn fit_contents(app: &AppHandle, label: &str, width: f64, height: f64) {
    let (Some(rule), Some(window)) = (scale_rule(label), app.get_webview_window(label)) else {
        return;
    };
    let scale = rule.at(width, height);
    let previous = applied().lock().unwrap().insert(label.to_string(), scale);
    let rescaled = previous != Some(scale);
    if label == CONTROL_LABEL {
        fit_control_height(&window, width, height, scale, rescaled);
    }
    if !rescaled {
        return;
    }
    if label == CONTROL_LABEL {
        crate::glass_buttons::bar_look::scale_bar(scale);
    }
    zoom(&window, scale);
}

pub fn restore_zoom(window: &WebviewWindow) {
    let scale = applied().lock().unwrap().get(window.label()).copied();
    if let Some(scale) = scale {
        zoom(window, scale);
    }
}
