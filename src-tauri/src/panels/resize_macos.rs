use std::sync::Mutex;

use tauri::AppHandle;
use tauri_nspanel::objc2::runtime::{AnyClass, AnyObject};
use tauri_nspanel::objc2::{class, msg_send};
use tauri_nspanel::objc2_foundation::{NSPoint, NSRect, NSSize};
use tauri_nspanel::ManagerExt;

use super::macos::reposition_visible_session;
use super::pull::{Extent, Grip, Limits};
use super::sizes::size_changed;
use super::{CONTROL_LABEL, PANEL_GAP, SESSION_CONSTRAINTS, SESSION_LABEL};

struct Pull {
    grip: Grip,
    pointer: NSPoint,
    bar: NSRect,
    start: Extent,
    limits: Limits,
}

static PULL: Mutex<Option<Pull>> = Mutex::new(None);

fn mouse_events() -> &'static AnyClass {
    class!(NSEvent)
}

fn pointer() -> NSPoint {
    unsafe { msg_send![mouse_events(), mouseLocation] }
}

fn button_is_down() -> bool {
    let pressed: usize = unsafe { msg_send![mouse_events(), pressedMouseButtons] };
    pressed & 1 == 1
}

fn limits(grip: Grip, panel: NSRect, bar: NSRect, screen: NSRect) -> Limits {
    let centre = bar.origin.x + bar.size.width / 2.0;
    let room_beside = (centre - screen.origin.x).min(screen.origin.x + screen.size.width - centre);
    let room_below = panel.origin.y - screen.origin.y;
    let room_above = screen.origin.y + screen.size.height - bar.origin.y - bar.size.height;
    let room = if grip.holds_top() {
        room_above
    } else {
        room_below
    };
    Limits {
        smallest: Extent {
            width: SESSION_CONSTRAINTS.min_width,
            height: SESSION_CONSTRAINTS.min_height,
        },
        largest: Extent {
            width: 2.0 * room_beside,
            height: panel.size.height + room,
        },
    }
}

pub fn start_pull(app: &AppHandle, grip: Grip) {
    let (Ok(control), Ok(session)) = (
        app.get_webview_panel(CONTROL_LABEL),
        app.get_webview_panel(SESSION_LABEL),
    ) else {
        return;
    };
    let bar: NSRect = unsafe { msg_send![control.as_panel(), frame] };
    let panel: NSRect = unsafe { msg_send![session.as_panel(), frame] };
    let screen: *mut AnyObject = unsafe { msg_send![session.as_panel(), screen] };
    if screen.is_null() {
        return;
    }
    let visible: NSRect = unsafe { msg_send![screen, visibleFrame] };
    *PULL.lock().unwrap() = Some(Pull {
        grip,
        pointer: pointer(),
        bar,
        start: Extent {
            width: panel.size.width,
            height: panel.size.height,
        },
        limits: limits(grip, panel, bar, visible),
    });
}

pub fn follow_pull(app: &AppHandle) {
    if !button_is_down() {
        end_pull();
        return;
    }
    let (Ok(control), Ok(session)) = (
        app.get_webview_panel(CONTROL_LABEL),
        app.get_webview_panel(SESSION_LABEL),
    ) else {
        return;
    };
    let (bar, frame) = {
        let pull = PULL.lock().unwrap();
        let Some(pull) = pull.as_ref() else {
            return;
        };
        let now = pointer();
        let size = pull.grip.pull(
            pull.start,
            now.x - pull.pointer.x,
            pull.pointer.y - now.y,
            &pull.limits,
        );
        let rise = if pull.grip.holds_top() {
            size.height - pull.start.height
        } else {
            0.0
        };
        let bar = NSPoint::new(pull.bar.origin.x, pull.bar.origin.y + rise);
        let left = bar.x + (pull.bar.size.width - size.width) / 2.0;
        let bottom = bar.y - PANEL_GAP - size.height;
        (
            bar,
            NSRect::new(
                NSPoint::new(left, bottom),
                NSSize::new(size.width, size.height),
            ),
        )
    };
    unsafe {
        let _: () = msg_send![control.as_panel(), setFrameOrigin: bar];
        let _: () = msg_send![session.as_panel(), setFrame: frame, display: true];
    }
}

pub fn end_pull() {
    *PULL.lock().unwrap() = None;
}

pub fn panel_resized(app: &AppHandle, label: &str) {
    let Ok(panel) = app.get_webview_panel(label) else {
        return;
    };
    let frame: NSRect = unsafe { msg_send![panel.as_panel(), frame] };
    size_changed(app, label, frame.size.width, frame.size.height);
    reposition_visible_session(app);
}
