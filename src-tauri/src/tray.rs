//! Tray / menu-bar icon and its menu.

use crate::view::{TrayState, View};
use tauri::image::Image;
use tauri::menu::{AboutMetadata, CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Runtime};

pub const TRAY_ID: &str = "caffeinate";

pub mod ids {
    pub const ENABLED: &str = "enabled";
    pub const RESUME: &str = "resume";
    pub const PAUSE_30: &str = "pause-30";
    pub const PAUSE_60: &str = "pause-60";
    pub const PAUSE_TOMORROW: &str = "pause-tomorrow";
    pub const RULES: &str = "rules";
    pub const AUTOSTART: &str = "autostart";
    pub const QUIT: &str = "quit";
    pub const RULE_PREFIX: &str = "rule:";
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

pub fn build_menu<R: Runtime>(
    app: &AppHandle<R>,
    view: &View,
    autostart: bool,
) -> tauri::Result<Menu<R>> {
    let s = view.strings();
    let mut items: Vec<Box<dyn IsMenuItem<R>>> = Vec::new();

    items.push(Box::new(MenuItem::with_id(
        app,
        "status",
        &view.summary,
        false,
        None::<&str>,
    )?));
    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(CheckMenuItem::with_id(
        app,
        ids::ENABLED,
        s.enabled,
        true,
        view.config.enabled,
        None::<&str>,
    )?));
    if view.paused {
        items.push(Box::new(MenuItem::with_id(
            app,
            ids::RESUME,
            s.resume_now,
            true,
            None::<&str>,
        )?));
    }
    for (id, label) in [
        (ids::PAUSE_30, s.pause_30),
        (ids::PAUSE_60, s.pause_60),
        (ids::PAUSE_TOMORROW, s.pause_tomorrow),
    ] {
        items.push(Box::new(MenuItem::with_id(
            app,
            id,
            label,
            view.config.enabled,
            None::<&str>,
        )?));
    }

    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(
        app,
        "rules-header",
        s.rules,
        false,
        None::<&str>,
    )?));
    if view.config.rules.is_empty() {
        items.push(Box::new(MenuItem::with_id(
            app,
            "no-rules",
            s.no_rules,
            false,
            None::<&str>,
        )?));
    }
    for rule in &view.config.rules {
        let id = format!("{}{}", ids::RULE_PREFIX, rule.id);
        items.push(Box::new(CheckMenuItem::with_id(
            app,
            id,
            &rule.name,
            true,
            rule.enabled,
            None::<&str>,
        )?));
    }

    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(
        app,
        ids::RULES,
        s.rules_window,
        true,
        Some("CmdOrCtrl+,"),
    )?));
    items.push(Box::new(CheckMenuItem::with_id(
        app,
        ids::AUTOSTART,
        s.launch_at_login,
        true,
        autostart,
        None::<&str>,
    )?));
    let about = AboutMetadata {
        name: Some("Caffeinate".into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        copyright: Some("MIT License".into()),
        website: Some("https://github.com/andersonflima/caffeinate".into()),
        website_label: Some("github.com/andersonflima/caffeinate".into()),
        icon: Image::from_bytes(include_bytes!("../icons/128x128@2x.png")).ok(),
        ..Default::default()
    };
    items.push(Box::new(PredefinedMenuItem::about(
        app,
        Some(s.about),
        Some(about),
    )?));
    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(
        app,
        ids::QUIT,
        s.quit,
        true,
        Some("CmdOrCtrl+Q"),
    )?));

    let refs: Vec<&dyn IsMenuItem<R>> = items.iter().map(|item| item.as_ref()).collect();
    Menu::with_items(app, &refs)
}

pub fn create<R: Runtime>(
    app: &AppHandle<R>,
    view: &View,
    autostart: bool,
) -> tauri::Result<TrayIcon<R>> {
    let menu = build_menu(app, view, autostart)?;
    let builder = TrayIconBuilder::with_id(TRAY_ID);
    // macOS draws template glyphs in the menu bar's own color (light/dark).
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(icon(view.tray)?);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.icon(icon(view.tray)?);
    builder
        .tooltip(format!("Caffeinate — {}", view.summary))
        .menu(&menu)
        .show_menu_on_left_click(true)
        .build(app)
}

/// Refreshes icon, tooltip and menu after a state change.
pub fn update<R: Runtime>(app: &AppHandle<R>, view: &View, autostart: bool) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    #[cfg(target_os = "macos")]
    tray.set_icon_templated(Some(icon(view.tray)?))?;
    #[cfg(not(target_os = "macos"))]
    tray.set_icon(Some(icon(view.tray)?))?;
    tray.set_tooltip(Some(format!("Caffeinate — {}", view.summary)))?;
    tray.set_menu(Some(build_menu(app, view, autostart)?))?;
    Ok(())
}
