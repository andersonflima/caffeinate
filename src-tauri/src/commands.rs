//! IPC commands for the rules window.

use crate::view::View;
use crate::worker::Worker;
use caffeinate_core::{Command, Response, Rule};
use caffeinate_platform::{installed_apps, running_apps};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt as _;
use tauri_plugin_opener::OpenerExt as _;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    view: View,
    strings: &'static caffeinate_core::Strings,
    autostart: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppChoice {
    name: String,
    #[serde(rename = "bundleID")]
    bundle_id: Option<String>,
    path: String,
    running: bool,
}

#[tauri::command]
pub fn get_state(app: AppHandle, worker: State<'_, Worker>) -> WindowState {
    let view = worker.view();
    let strings = view.strings();
    WindowState {
        view,
        strings,
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
    }
}

/// Generic entry point: the window sends core [`Command`]s.
#[tauri::command]
pub fn send(command: Command, worker: State<'_, Worker>) -> Response {
    worker.send(command)
}

/// Running apps first, then installed ones (macOS folders, Linux .desktop).
#[tauri::command]
pub async fn list_apps() -> Vec<AppChoice> {
    let running = running_apps();
    let mut seen: std::collections::HashSet<String> =
        running.iter().map(|a| a.path.to_lowercase()).collect();
    let installed = installed_apps()
        .into_iter()
        .filter(|a| seen.insert(a.path.to_lowercase()));
    running
        .into_iter()
        .chain(installed)
        .map(|a| AppChoice {
            name: a.name,
            bundle_id: a.bundle_id,
            path: a.path,
            running: a.running,
        })
        .collect()
}

/// Native picker for an app bundle (macOS) or executable (Windows/Linux).
#[tauri::command]
pub async fn choose_app(
    app: AppHandle,
    worker: State<'_, Worker>,
) -> Result<Option<Response>, String> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title(worker.view().strings().choose_app);
    #[cfg(target_os = "macos")]
    {
        dialog = dialog
            .set_directory("/Applications")
            .add_filter("App", &["app"]);
    }
    #[cfg(windows)]
    {
        if let Some(start_menu) = std::env::var_os("ProgramData") {
            dialog = dialog.set_directory(
                std::path::Path::new(&start_menu).join(r"Microsoft\Windows\Start Menu\Programs"),
            );
        }
        dialog = dialog.add_filter("App", &["exe", "lnk"]);
    }
    let Some(picked) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let path = path.to_string_lossy().into_owned();
    let rule = rule_for_path(&path);
    Ok(Some(worker.send(Command::AddRule { rule })))
}

fn rule_for_path(path: &str) -> Rule {
    let name = caffeinate_core::rule::file_stem(path);
    #[cfg(target_os = "macos")]
    {
        let bundle_id = installed_or_running(path).and_then(|a| a.bundle_id);
        Rule::app(&name, bundle_id.as_deref(), Some(path))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Rule::app(&name, None, Some(path))
    }
}

#[cfg(target_os = "macos")]
fn installed_or_running(path: &str) -> Option<caffeinate_platform::AppCandidate> {
    installed_apps()
        .into_iter()
        .chain(running_apps())
        .find(|a| a.path == path)
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| e.to_string())?;
    launcher.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reveal_config(app: AppHandle, worker: State<'_, Worker>) -> Result<(), String> {
    app.opener()
        .reveal_item_in_dir(worker.view().rules_path)
        .map_err(|e| e.to_string())
}
