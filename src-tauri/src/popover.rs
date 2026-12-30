//! Tray popover: a small frameless webview anchored to the tray icon. Unlike a
//! native tray menu it stays open while rules are toggled, and closes on focus
//! loss, Esc, or actions that navigate (see `caffeinate_core::popover`).

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position, Rect, Size, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const LABEL: &str = "popover";
const WIDTH: f64 = 320.0;
const GAP: f64 = 6.0;

/// Last tray anchor (physical) and when the popover was hidden by focus loss.
#[derive(Default)]
pub struct PopoverState {
    anchor: Mutex<Option<(PhysicalPosition<f64>, PhysicalSize<f64>)>>,
    hidden_at: Mutex<Option<Instant>>,
}

fn physical(rect: &Rect, scale: f64) -> (PhysicalPosition<f64>, PhysicalSize<f64>) {
    let position = match rect.position {
        Position::Physical(p) => PhysicalPosition::new(f64::from(p.x), f64::from(p.y)),
        Position::Logical(l) => PhysicalPosition::new(l.x * scale, l.y * scale),
    };
    let size = match rect.size {
        Size::Physical(s) => PhysicalSize::new(f64::from(s.width), f64::from(s.height)),
        Size::Logical(l) => PhysicalSize::new(l.width * scale, l.height * scale),
    };
    (position, size)
}

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("popover.html".into()))
        .title("Caffeinate")
        .inner_size(WIDTH, 420.0)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .shadow(true)
        .visible(false)
        .focused(true)
        .build()?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            hide(&handle);
        }
    });
    Ok(window)
}

/// Places the popover under (or, for bottom taskbars, above) the tray icon,
/// clamped to the icon's monitor. Without an anchor (Linux), top-right.
fn place(window: &WebviewWindow, anchor: Option<(PhysicalPosition<f64>, PhysicalSize<f64>)>) {
    let Ok(size) = window.outer_size() else { return };
    let (w, h) = (f64::from(size.width), f64::from(size.height));
    let scale = window.scale_factor().unwrap_or(1.0);
    let monitors = window.available_monitors().unwrap_or_default();
    let point = anchor.map(|(p, s)| (p.x + s.width / 2.0, p.y + s.height / 2.0));
    let monitor = point
        .and_then(|(x, y)| {
            monitors.iter().find(|m| {
                let (mp, ms) = (m.position(), m.size());
                x >= f64::from(mp.x)
                    && x < f64::from(mp.x) + f64::from(ms.width)
                    && y >= f64::from(mp.y)
                    && y < f64::from(mp.y) + f64::from(ms.height)
            })
        })
        .cloned()
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    let (mx, my) = (f64::from(monitor.position().x), f64::from(monitor.position().y));
    let (mw, mh) = (f64::from(monitor.size().width), f64::from(monitor.size().height));
    let gap = GAP * scale;

    let (x, y) = match anchor {
        Some((p, s)) => {
            let x = p.x + s.width / 2.0 - w / 2.0;
            let below = p.y + s.height / 2.0 < my + mh / 2.0;
            let y = if below { p.y + s.height + gap } else { p.y - h - gap };
            (x, y)
        }
        None => (mx + mw - w - 12.0 * scale, my + 36.0 * scale),
    };
    let x = x.clamp(mx + gap, (mx + mw - w - gap).max(mx));
    let y = y.clamp(my, (my + mh - h).max(my));
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Tray click: show at the icon, or hide when already open.
pub fn toggle(app: &AppHandle, rect: Option<&Rect>) {
    let state = app.state::<PopoverState>();
    // The click that closed it by stealing focus must not reopen it.
    let just_hidden = state
        .hidden_at
        .lock()
        .map(|t| t.is_some_and(|t| t.elapsed() < Duration::from_millis(250)))
        .unwrap_or(false);
    let Ok(window) = window(app) else { return };
    if window.is_visible().unwrap_or(false) || just_hidden {
        hide(app);
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let anchor = rect.map(|r| physical(r, scale));
    if let Ok(mut slot) = state.anchor.lock() {
        *slot = anchor;
    }
    place(&window, anchor);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = tauri::Emitter::emit(&window, "popover-shown", ());
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            if let Ok(mut t) = app.state::<PopoverState>().hidden_at.lock() {
                *t = Some(Instant::now());
            }
        }
    }
}

/// Fits the window to its content (CSS pixels) and re-anchors it.
pub fn resize(app: &AppHandle, height: f64) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let height = height.clamp(160.0, 720.0);
    let _ = window.set_size(LogicalSize::new(WIDTH, height));
    let anchor = app.state::<PopoverState>().anchor.lock().ok().and_then(|a| *a);
    place(&window, anchor);
}
