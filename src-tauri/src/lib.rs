//! Caffeinate tray app (Tauri v2).

mod commands;
mod tray;
mod view;
mod worker;

use caffeinate_core::{ipc, Command, Lang};
use std::str::FromStr;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_deep_link::DeepLinkExt as _;
use tray::ids;
use worker::Worker;

pub const RULES_WINDOW: &str = "rules";

fn autostart_enabled(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

fn open_rules_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(RULES_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let title = app.state::<Worker>().view().strings().window_title;
    let built = WebviewWindowBuilder::new(app, RULES_WINDOW, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(640.0, 680.0)
        .min_inner_size(520.0, 420.0)
        .center()
        .focused(true)
        .build();
    match built {
        Ok(window) => {
            let _ = window.set_focus();
        }
        Err(e) => eprintln!("caffeinate: rules window: {e}"),
    }
}

fn handle_urls(app: &AppHandle, urls: impl IntoIterator<Item = String>) {
    let worker = app.state::<Worker>();
    for url in urls {
        match Command::from_url(&url) {
            Some(command) => {
                worker.send(command);
            }
            None => eprintln!("caffeinate: ignored URL {url}"),
        }
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    let worker = app.state::<Worker>();
    let view = worker.view();
    let command = match id {
        ids::ENABLED => Some(if view.config.enabled {
            Command::Disable
        } else {
            Command::Enable
        }),
        ids::RESUME => Some(Command::Resume),
        ids::PAUSE_30 => Some(Command::Pause { minutes: 30 }),
        ids::PAUSE_60 => Some(Command::Pause { minutes: 60 }),
        ids::PAUSE_TOMORROW => Some(Command::PauseUntilTomorrow),
        ids::RULES => {
            open_rules_window(app);
            None
        }
        ids::AUTOSTART => {
            let launcher = app.autolaunch();
            let result = if autostart_enabled(app) {
                launcher.disable()
            } else {
                launcher.enable()
            };
            if let Err(e) = result {
                eprintln!("caffeinate: autostart: {e}");
            }
            refresh_tray(app);
            None
        }
        ids::QUIT => {
            worker.shutdown();
            app.exit(0);
            None
        }
        other => other
            .strip_prefix(ids::RULE_PREFIX)
            .and_then(|id| uuid::Uuid::from_str(id).ok())
            .and_then(|id| {
                let mut rule = view.config.rules.iter().find(|r| r.id == id)?.clone();
                rule.enabled = !rule.enabled;
                Some(Command::UpdateRule { rule })
            }),
    };
    if let Some(command) = command {
        worker.send(command);
    }
}

fn refresh_tray(app: &AppHandle) {
    let view = app.state::<Worker>().view();
    if let Err(e) = tray::update(app, &view, autostart_enabled(app)) {
        eprintln!("caffeinate: tray update: {e}");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let lang = Lang::from_locale(sys_locale::get_locale().as_deref());

    let app = tauri::Builder::default()
        // Must be first: a second launch (e.g. a caffeinate:// link) hands its
        // URL to the running instance and exits.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            open_rules_window(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::send,
            commands::list_apps,
            commands::choose_app,
            commands::set_autostart,
            commands::reveal_config
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            let worker = Worker::start(lang, move |view| {
                let app = handle.clone();
                let view = view.clone();
                let _ = handle.run_on_main_thread(move || {
                    if let Err(e) = tray::update(&app, &view, autostart_enabled(&app)) {
                        eprintln!("caffeinate: tray update: {e}");
                    }
                    let _ = app.emit("state-changed", ());
                });
            });
            app.manage(worker.clone());

            tray::create(
                app.handle(),
                &worker.view(),
                autostart_enabled(app.handle()),
            )?;
            app.on_menu_event(|app, event| on_menu(app, event.id().as_ref()));

            let ipc_worker = worker.clone();
            if let Err(e) = ipc::serve(move |command| ipc_worker.send(command)) {
                eprintln!("caffeinate: caffeinatectl socket unavailable: {e}");
            }

            #[cfg(any(windows, target_os = "linux"))]
            if let Err(e) = app.deep_link().register_all() {
                eprintln!("caffeinate: URL scheme not registered: {e}");
            }
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                handle_urls(app.handle(), urls.into_iter().map(|u| u.to_string()));
            }
            let link_handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                handle_urls(
                    &link_handle,
                    event.urls().into_iter().map(|u| u.to_string()),
                );
            });
            Ok(())
        })
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(e) => {
            eprintln!("caffeinate: failed to start: {e}");
            std::process::exit(1);
        }
    };

    app.run(|app, event| match event {
        // Closing the rules window must not quit a tray app.
        RunEvent::ExitRequested {
            api, code: None, ..
        } => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(worker) = app.try_state::<Worker>() {
                worker.shutdown();
            }
        }
        _ => {}
    });
}
