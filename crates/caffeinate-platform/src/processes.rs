use caffeinate_core::programs::{script_name, ProcessNode};
use caffeinate_core::{ObservedProcess, Sensors, SystemSnapshot};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Reads the process tree: names, executables, interpreter scripts, parents
/// and whether each process runs in a terminal.
pub fn scan(system: &mut System) -> Vec<ProcessNode> {
    scan_with(system, false)
}

/// Like [`scan`]; `with_env` also reads environments to name the terminal
/// (`TERM_PROGRAM`…), used by the picker only.
pub fn scan_with(system: &mut System, with_env: bool) -> Vec<ProcessNode> {
    let mut kind = ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet);
    if with_env {
        kind = kind.with_environ(UpdateKind::OnlyIfNotSet);
    }
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    #[allow(unused_mut)]
    let mut nodes: Vec<ProcessNode> = system
        .processes()
        .iter()
        .filter_map(|(pid, process)| {
            let name = process.name().to_string_lossy().into_owned();
            if name.is_empty() {
                return None;
            }
            let args: Vec<String> = process.cmd().iter().map(|a| a.to_string_lossy().into_owned()).collect();
            Some(ProcessNode {
                pid: pid.as_u32(),
                parent: process.parent().map(|p| p.as_u32()),
                script: script_name(&name, &args),
                exe: process.exe().map(|p| p.to_string_lossy().into_owned()),
                has_tty: has_terminal(pid.as_u32()),
                term_program: with_env
                    .then(|| {
                        let vars: Vec<(String, String)> = process
                            .environ()
                            .iter()
                            .filter_map(|v| v.to_str()?.split_once('=').map(|(k, v)| (k.to_owned(), v.to_owned())))
                            .collect();
                        caffeinate_core::programs::terminal_from_env(&vars)
                    })
                    .flatten(),
                name,
            })
        })
        .collect();
    #[cfg(windows)]
    caffeinate_core::programs::mark_console_descendants(&mut nodes);
    nodes
}

/// A fresh process tree (for the "Terminal program" picker).
pub fn process_tree() -> Vec<ProcessNode> {
    System::new()
        .map(|mut system| scan_with(&mut system, true))
        .unwrap_or_default()
}

/// Real sensors: lid, power source and the process table (refreshed at most
/// every [`OsSensors::PROCESS_REFRESH`] to keep CPU use negligible).
pub struct OsSensors {
    system: Option<System>,
    last_refresh: Option<Instant>,
    processes: Vec<ObservedProcess>,
    bundles: HashSet<String>,
    #[cfg(target_os = "macos")]
    bundle_ids: crate::macos::BundleIdCache,
}

impl Default for OsSensors {
    fn default() -> Self {
        Self::new()
    }
}

impl OsSensors {
    pub const PROCESS_REFRESH: Duration = Duration::from_secs(4);

    pub fn new() -> Self {
        #[cfg(windows)]
        crate::windows::start_lid_listener();
        Self {
            system: System::new().ok(),
            last_refresh: None,
            processes: Vec::new(),
            bundles: HashSet::new(),
            #[cfg(target_os = "macos")]
            bundle_ids: Default::default(),
        }
    }

    /// Forces the next [`Sensors::fill_processes`] to rescan.
    pub fn invalidate(&mut self) {
        self.last_refresh = None;
    }

    fn refresh(&mut self) {
        if self.last_refresh.is_some_and(|t| t.elapsed() < Self::PROCESS_REFRESH) {
            return;
        }
        self.last_refresh = Some(Instant::now());
        let Some(system) = self.system.as_mut() else { return };
        let nodes = scan(system);
        self.bundles.clear();
        #[cfg(target_os = "macos")]
        for exe in nodes.iter().filter_map(|n| n.exe.as_deref()) {
            if let Some(id) = self.bundle_ids.bundle_id_for_exe(exe) {
                self.bundles.insert(id.to_lowercase());
            }
        }
        self.processes = nodes
            .into_iter()
            .map(|n| ObservedProcess {
                name: n.name,
                exe: n.exe,
                has_terminal: n.has_tty,
                script: n.script,
            })
            .collect();
    }
}

#[cfg(target_os = "macos")]
fn has_terminal(pid: u32) -> bool {
    crate::macos::has_terminal(pid)
}

#[cfg(target_os = "linux")]
fn has_terminal(pid: u32) -> bool {
    crate::linux::has_terminal(pid)
}

/// Windows: decided from console ancestry after the whole tree is read.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn has_terminal(_pid: u32) -> bool {
    false
}

impl Sensors for OsSensors {
    fn lid_closed(&mut self) -> bool {
        crate::power::is_lid_closed()
    }

    fn on_ac_power(&mut self) -> bool {
        crate::power::is_on_ac_power()
    }

    fn fill_processes(&mut self, snapshot: &mut SystemSnapshot) {
        self.refresh();
        snapshot.running_bundle_ids = self.bundles.clone();
        snapshot.processes = self.processes.clone();
    }
}
