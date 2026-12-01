use caffeinate_core::{ObservedProcess, Sensors, SystemSnapshot};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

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
        if self
            .last_refresh
            .is_some_and(|t| t.elapsed() < Self::PROCESS_REFRESH)
        {
            return;
        }
        self.last_refresh = Some(Instant::now());
        let Some(system) = self.system.as_mut() else {
            return;
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
        );
        self.processes.clear();
        self.bundles.clear();
        for (pid, process) in system.processes() {
            let name = process.name().to_string_lossy().into_owned();
            if name.is_empty() {
                continue;
            }
            let exe = process.exe().map(|p| p.to_string_lossy().into_owned());
            #[cfg(target_os = "macos")]
            if let Some(id) = exe
                .as_deref()
                .and_then(|e| self.bundle_ids.bundle_id_for_exe(e))
            {
                self.bundles.insert(id.to_lowercase());
            }
            let has_terminal = has_terminal(pid.as_u32());
            self.processes.push(ObservedProcess {
                name,
                exe,
                has_terminal,
            });
        }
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

/// Windows has no controlling-terminal concept: every process counts.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn has_terminal(_pid: u32) -> bool {
    true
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
