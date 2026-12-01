use caffeinate_core::ResolvedApp;

/// An app the user can pick for an app rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppCandidate {
    pub name: String,
    /// macOS bundle identifier.
    pub bundle_id: Option<String>,
    /// `.app` bundle (macOS) or executable path (Windows/Linux).
    pub path: String,
    pub running: bool,
}

/// Apps running now, for the "Running app" picker.
pub fn running_apps() -> Vec<AppCandidate> {
    let mut apps = platform_running_apps();
    dedupe_and_sort(&mut apps);
    apps
}

/// Installed apps (macOS application folders, Linux `.desktop` entries).
/// Windows relies on the file picker (the Start Menu folder) instead.
pub fn installed_apps() -> Vec<AppCandidate> {
    #[cfg(target_os = "macos")]
    let mut apps = crate::macos::installed_apps();
    #[cfg(target_os = "linux")]
    let mut apps = crate::linux::installed_apps();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let mut apps: Vec<AppCandidate> = Vec::new();
    dedupe_and_sort(&mut apps);
    apps
}

/// Maps an executable name (e.g. from an old `terminals.conf`) to an app.
pub fn resolve_executable(name: &str) -> Option<ResolvedApp> {
    let wanted = name.to_lowercase();
    #[cfg(target_os = "macos")]
    {
        crate::macos::resolve_executable(&wanted)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let exe_name = |path: &str| -> String {
            let base = path
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(path)
                .to_lowercase();
            base.strip_suffix(".exe").map(str::to_owned).unwrap_or(base)
        };
        running_apps()
            .into_iter()
            .chain(installed_apps())
            .find(|app| exe_name(&app.path) == wanted)
            .map(|app| ResolvedApp {
                name: app.name,
                bundle_id: app.bundle_id,
                path: Some(app.path),
            })
    }
}

fn dedupe_and_sort(apps: &mut Vec<AppCandidate>) {
    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.path.cmp(&b.path))
    });
    apps.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path));
}

#[cfg(target_os = "macos")]
fn platform_running_apps() -> Vec<AppCandidate> {
    crate::macos::running_apps()
}

#[cfg(not(target_os = "macos"))]
fn platform_running_apps() -> Vec<AppCandidate> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_user(UpdateKind::OnlyIfNotSet),
    );
    let me = sysinfo::get_current_pid()
        .ok()
        .and_then(|pid| system.process(pid))
        .and_then(|p| p.user_id().cloned());
    system
        .processes()
        .values()
        .filter(|p| me.is_none() || p.user_id() == me.as_ref())
        .filter_map(|p| {
            let exe = p.exe()?.to_string_lossy().into_owned();
            if is_system_path(&exe) {
                return None;
            }
            let name = caffeinate_core::rule::file_stem(&exe);
            Some(AppCandidate {
                name,
                bundle_id: None,
                path: exe,
                running: true,
            })
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn is_system_path(exe: &str) -> bool {
    let lower = exe.to_lowercase().replace('\\', "/");
    [
        "c:/windows/",
        "/usr/lib/",
        "/usr/libexec/",
        "/lib/",
        "/sbin/",
        "/usr/sbin/",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}
