use std::collections::HashSet;
use time::OffsetDateTime;

/// A running process as seen by the engine.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObservedProcess {
    /// Executable name (no path).
    pub name: String,
    /// Full executable path, when the OS exposes it.
    pub exe: Option<String>,
    /// Attached to a terminal (TTY on macOS/Linux, console ancestry on Windows).
    pub has_terminal: bool,
    /// For interpreters, the program they run (`node …/gemini` -> `gemini`).
    pub script: Option<String>,
}

impl ObservedProcess {
    pub fn new(name: &str, has_terminal: bool) -> Self {
        Self {
            name: name.to_owned(),
            exe: None,
            has_terminal,
            script: None,
        }
    }

    pub fn with_script(mut self, script: &str) -> Self {
        self.script = Some(script.to_owned());
        self
    }

    pub fn with_exe(mut self, exe: &str) -> Self {
        self.exe = Some(exe.to_owned());
        self
    }
}

/// The state of the machine the engine decides on. Built from real sensors by
/// the platform layer and injected directly by tests.
#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    /// Lower-cased macOS bundle identifiers of running apps.
    pub running_bundle_ids: HashSet<String>,
    pub processes: Vec<ObservedProcess>,
    pub on_ac_power: bool,
    pub lid_closed: bool,
    pub now: OffsetDateTime,
}

impl SystemSnapshot {
    pub fn new(now: OffsetDateTime) -> Self {
        Self {
            running_bundle_ids: HashSet::new(),
            processes: Vec::new(),
            on_ac_power: true,
            lid_closed: false,
            now,
        }
    }

    pub fn with_bundles<'a>(mut self, ids: impl IntoIterator<Item = &'a str>) -> Self {
        self.running_bundle_ids = ids.into_iter().map(str::to_lowercase).collect();
        self
    }

    pub fn with_processes(mut self, processes: Vec<ObservedProcess>) -> Self {
        self.processes = processes;
        self
    }

    pub fn on_ac(mut self, on_ac: bool) -> Self {
        self.on_ac_power = on_ac;
        self
    }

    pub fn lid_closed(mut self, closed: bool) -> Self {
        self.lid_closed = closed;
        self
    }
}
