//! Tray / menu-bar icon and its menu.

use crate::view::{TrayState, View};
use tauri::image::Image;
use tauri::menu::{AboutMetadata, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};

pub const TRAY_ID: &str = "caffeinate";

pub mod ids {
    pub const OPEN_PANEL: &str = "open-panel";
    pub const RULES: &str = "rules";
    pub const QUIT: &str = "quit";
}

/// Glyph bytes for a state, picked for the menu bar / taskbar appearance.
fn icon_bytes(state: TrayState) -> &'static [u8] {
    #[cfg(target_os = "macos")]
    {
        match state {
            TrayState::Holding => include_bytes!("../icons/tray/holding-template@2x.png"),
            TrayState::Idle => include_bytes!("../icons/tray/idle-template@2x.png"),
            TrayState::Paused => include_bytes!("../icons/tray/paused-template@2x.png"),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Light glyphs on dark taskbars/panels, dark glyphs on light ones.
        let dark = matches!(dark_light::detect(), Ok(dark_light::Mode::Dark));
        match (state, dark) {
            (TrayState::Holding, true) => include_bytes!("../icons/tray/holding-dark@64.png"),
            (TrayState::Idle, true) => include_bytes!("../icons/tray/idle-dark@64.png"),
            (TrayState::Paused, true) => include_bytes!("../icons/tray/paused-dark@64.png"),
            (TrayState::Holding, false) => include_bytes!("../icons/tray/holding-light@64.png"),
            (TrayState::Idle, false) => include_bytes!("../icons/tray/idle-light@64.png"),
            (TrayState::Paused, false) => include_bytes!("../icons/tray/paused-light@64.png"),
        }
    }
}

fn icon(state: TrayState) -> tauri::Result<Image<'static>> {
    Image::from_bytes(icon_bytes(state))
}

/// Small native menu (right click; the only menu on Linux, where tray clicks
/// are not reported). Everything else lives in the popover.
pub fn build_menu<R: Runtime>(app: &AppHandle<R>, view: &View) -> tauri::Result<Menu<R>> {
    let s = view.strings();
    let about = AboutMetadata {
        name: Some("Caffeinate".into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        copyright: Some("MIT License".into()),
        website: Some("https://github.com/andersonflima/caffeinate".into()),
        website_label: Some("github.com/andersonflima/caffeinate".into()),
        icon: Image::from_bytes(include_bytes!("../icons/128x128@2x.png")).ok(),
        ..Default::default()
    };
    let items: Vec<Box<dyn IsMenuItem<R>>> = vec![
        Box::new(MenuItem::with_id(
            app,
            ids::OPEN_PANEL,
            s.open_panel,
            true,
            None::<&str>,
        )?),
        Box::new(MenuItem::with_id(app, ids::RULES, s.rules_window, true, None::<&str>)?),
        Box::new(PredefinedMenuItem::about(app, Some(s.about), Some(about))?),
        Box::new(PredefinedMenuItem::separator(app)?),
        Box::new(MenuItem::with_id(app, ids::QUIT, s.quit, true, None::<&str>)?),
    ];
    let refs: Vec<&dyn IsMenuItem<R>> = items.iter().map(|item| item.as_ref()).collect();
    Menu::with_items(app, &refs)
}

pub fn create(app: &AppHandle, view: &View) -> tauri::Result<TrayIcon> {
    let menu = build_menu(app, view)?;
    let builder = TrayIconBuilder::with_id(TRAY_ID);
    // macOS draws template glyphs in the menu bar's own color (light/dark).
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(icon(view.tray)?);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.icon(icon(view.tray)?);
    builder
        .tooltip(format!("Caffeinate — {}", view.summary))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                crate::popover::toggle(tray.app_handle(), Some(&rect));
            }
        })
        .build(app)
}

/// Refreshes icon and tooltip after a state change.
pub fn update<R: Runtime>(app: &AppHandle<R>, view: &View) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    #[cfg(target_os = "macos")]
    tray.set_icon_templated(Some(icon(view.tray)?))?;
    #[cfg(not(target_os = "macos"))]
    tray.set_icon(Some(icon(view.tray)?))?;
    tray.set_tooltip(Some(format!("Caffeinate — {}", view.summary)))?;
    // Native menu labels follow the interface language.
    static MENU_LANG: std::sync::Mutex<Option<caffeinate_core::Lang>> = std::sync::Mutex::new(None);
    let mut last = MENU_LANG.lock().unwrap_or_else(|e| e.into_inner());
    if *last != Some(view.lang) {
        tray.set_menu(Some(build_menu(app, view)?))?;
        *last = Some(view.lang);
    }
    Ok(())
}
