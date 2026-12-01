//! IPC commands for the rules window.

use crate::view::View;
use crate::worker::Worker;
use caffeinate_core::popover::PopoverAction;
use caffeinate_core::programs::{self, Category, RunningProgram};
use caffeinate_core::{Command, Response, Rule};
use caffeinate_platform::{installed_apps, process_tree, running_apps};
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
    let mut seen: std::collections::HashSet<String> = running.iter().map(|a| a.path.to_lowercase()).collect();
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
pub async fn choose_app(app: AppHandle, worker: State<'_, Worker>) -> Result<Option<Response>, String> {
    let dialog = app.dialog().file().set_title(worker.view().strings().choose_app);
    #[cfg(target_os = "macos")]
    let dialog = dialog.set_directory("/Applications").add_filter("App", &["app"]);
    #[cfg(windows)]
    let dialog = {
        let start_menu = std::env::var_os("ProgramData")
            .map(|data| std::path::Path::new(&data).join(r"Microsoft\Windows\Start Menu\Programs"));
        let dialog = match start_menu {
            Some(dir) => dialog.set_directory(dir),
            None => dialog,
        };
        dialog.add_filter("App", &["exe", "lnk"])
    };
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
    let result = if enabled { launcher.enable() } else { launcher.disable() };
    result.map_err(|e| e.to_string())?;
    launcher.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reveal_config(app: AppHandle, worker: State<'_, Worker>) -> Result<(), String> {
    app.opener()
        .reveal_item_in_dir(worker.view().rules_path)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    key: &'static str,
    name: &'static str,
    running: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionGroup {
    category: Category,
    items: Vec<Suggestion>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalPrograms {
    running: Vec<RunningProgram>,
    suggestions: Vec<SuggestionGroup>,
}

/// What runs inside terminals now, plus one-click suggestions.
#[tauri::command]
pub async fn list_terminal_programs() -> TerminalPrograms {
    let nodes = process_tree();
    let suggestions = programs::suggestions()
        .into_iter()
        .map(|(category, tools)| SuggestionGroup {
            category,
            items: tools
                .into_iter()
                .map(|t| Suggestion {
                    key: t.key,
                    name: t.name,
                    running: programs::count_running(&nodes, t.key) > 0,
                })
                .collect(),
        })
        .collect();
    TerminalPrograms {
        running: programs::running_programs(&nodes),
        suggestions,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    valid: bool,
    running: usize,
    name: String,
}

/// Live feedback for a typed program name.
#[tauri::command]
pub async fn probe_program(name: String) -> Probe {
    if !programs::valid_name(&name) {
        return Probe {
            valid: false,
            running: 0,
            name: String::new(),
        };
    }
    Probe {
        valid: true,
        running: programs::count_running(&process_tree(), &name),
        name: programs::friendly_name(&name),
    }
}

/// Adds a process rule for a program key with its friendly name.
#[tauri::command]
pub fn add_program(key: String, worker: State<'_, Worker>) -> Response {
    if !programs::valid_name(&key) {
        return Response {
            ok: false,
            message: "invalid program name".into(),
            status: None,
        };
    }
    worker.send(Command::AddRule {
        rule: programs::rule_for(&key),
    })
}

/// Actions from the tray popover (see `caffeinate_core::popover`).
#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum UiAction {
    ToggleEnabled,
    ToggleRule { id: uuid::Uuid },
    ToggleAutostart,
    Pause30,
    Pause60,
    PauseTomorrow,
    Resume,
    OpenRules,
    Quit,
    Escape,
}

impl From<UiAction> for PopoverAction {
    fn from(action: UiAction) -> Self {
        match action {
            UiAction::ToggleEnabled => PopoverAction::ToggleEnabled,
            UiAction::ToggleRule { id } => PopoverAction::ToggleRule(id),
            UiAction::ToggleAutostart => PopoverAction::ToggleAutostart,
            UiAction::Pause30 => PopoverAction::Pause30,
            UiAction::Pause60 => PopoverAction::Pause60,
            UiAction::PauseTomorrow => PopoverAction::PauseTomorrow,
            UiAction::Resume => PopoverAction::Resume,
            UiAction::OpenRules => PopoverAction::OpenRules,
            UiAction::Quit => PopoverAction::Quit,
            UiAction::Escape => PopoverAction::Escape,
        }
    }
}

/// Runs a popover action. Toggles keep the popover open; the rest close it.
/// Returns whether it stays open.
#[tauri::command]
pub fn popover_action(app: AppHandle, action: UiAction, worker: State<'_, Worker>) -> bool {
    let action = PopoverAction::from(action);
    let view = worker.view();
    if let Some(command) = action.command(view.config.enabled, &view.config.rules) {
        worker.send(command);
    }
    match action {
        PopoverAction::ToggleAutostart => {
            let launcher = app.autolaunch();
            let enabled = launcher.is_enabled().unwrap_or(false);
            let result = if enabled { launcher.disable() } else { launcher.enable() };
            if let Err(e) = result {
                eprintln!("caffeinate: autostart: {e}");
            }
            let _ = tauri::Emitter::emit(&app, "state-changed", ());
        }
        PopoverAction::OpenRules => crate::open_rules_window(&app),
        PopoverAction::Quit => crate::quit(&app),
        _ => {}
    }
    let keeps_open = action.keeps_open();
    if !keeps_open {
        crate::popover::hide(&app);
    }
    keeps_open
}

#[tauri::command]
pub fn popover_resize(app: AppHandle, height: f64) {
    crate::popover::resize(&app, height);
}

#[tauri::command]
pub fn popover_hide(app: AppHandle) {
    crate::popover::hide(&app);
}

/// Adds the "Any terminal" rule.
#[tauri::command]
pub fn add_any_terminal(worker: State<'_, Worker>) -> Response {
    worker.send(Command::AddRule {
        rule: Rule::any_terminal(),
    })
}
