use crate::command::{Command, Response};
use crate::config::{write_atomic, AppConfig, ConfigStore};
use crate::engine::{evaluate, Decision, DecisionState};
use crate::i18n::Lang;
use crate::importer;
use crate::pause::PauseOption;
use crate::snapshot::SystemSnapshot;
use crate::status::StatusReport;
use std::time::SystemTime;
use time::macros::format_description;
use time::{Duration, OffsetDateTime};

/// What the OS should be asked to hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hold {
    pub system: bool,
    pub display: bool,
    /// Human-readable reason (names of the active rules).
    pub reason: String,
}

/// Keeps the machine awake (IOPM assertions, SetThreadExecutionState, logind inhibit…).
pub trait KeepAwake {
    /// Makes the OS hold exactly `hold`; called only when it changes.
    fn apply(&mut self, hold: &Hold) -> Result<(), String>;
}

/// Reads the machine state the engine needs.
pub trait Sensors {
    fn lid_closed(&mut self) -> bool;
    fn on_ac_power(&mut self) -> bool;
    /// Fills running apps and processes into `snapshot`.
    fn fill_processes(&mut self, snapshot: &mut SystemSnapshot);
}

/// Diagnostic sensor overrides (set through `caffeinatectl simulate`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Overrides {
    pub lid_closed: Option<bool>,
    pub on_ac_power: Option<bool>,
}

/// Owns the configuration, evaluates it against the sensors and drives the
/// keep-awake backend. Single-threaded: the app runs it on one worker thread
/// (Windows execution state is per thread).
pub struct Controller<K: KeepAwake, S: Sensors> {
    store: ConfigStore,
    config: AppConfig,
    decision: Decision,
    overrides: Overrides,
    keep: K,
    sensors: S,
    held: Hold,
    known_mtime: Option<SystemTime>,
    system_lang: Lang,
    last_status: Option<StatusReport>,
    last_snapshot: Option<SystemSnapshot>,
}

impl<K: KeepAwake, S: Sensors> Controller<K, S> {
    pub fn new(store: ConfigStore, keep: K, sensors: S, lang: Lang) -> Self {
        let config = store.load_or_create().unwrap_or_else(|e| {
            log_error(&format!("could not load rules, starting empty: {e}"));
            AppConfig::default()
        });
        let known_mtime = store.modified();
        Self {
            store,
            config,
            decision: Decision::none(DecisionState::Idle),
            overrides: Overrides::default(),
            keep,
            sensors,
            held: Hold::default(),
            known_mtime,
            system_lang: lang,
            last_status: None,
            last_snapshot: None,
        }
    }

    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    pub fn decision(&self) -> &Decision {
        &self.decision
    }

    pub fn store(&self) -> &ConfigStore {
        &self.store
    }

    /// Interface language: the configured one, else the system's.
    pub fn lang(&self) -> Lang {
        Lang::resolve(self.config.language.as_deref(), self.system_lang)
    }

    /// Label of each rule matching now (the terminals running, for "Any terminal").
    pub fn matching_labels(&self) -> Vec<(uuid::Uuid, String)> {
        let Some(snapshot) = &self.last_snapshot else {
            return Vec::new();
        };
        self.config
            .rules
            .iter()
            .filter_map(|r| crate::engine::match_label(r, snapshot).map(|l| (r.id, l)))
            .collect()
    }

    /// Ids of the rules keeping the machine awake right now.
    pub fn active_rule_ids(&self) -> Vec<uuid::Uuid> {
        self.decision.active_rules.iter().map(|r| r.id).collect()
    }

    pub fn overrides(&self) -> Overrides {
        self.overrides
    }

    pub fn held(&self) -> &Hold {
        &self.held
    }

    pub fn keep_awake(&self) -> &K {
        &self.keep
    }

    pub fn sensors_mut(&mut self) -> &mut S {
        &mut self.sensors
    }

    /// Re-reads sensors and applies the decision. Returns true when the
    /// decision or the configuration changed.
    pub fn tick(&mut self, now: OffsetDateTime) -> bool {
        let mut changed = self.reload_if_edited();
        if self.config.paused_until.is_some_and(|until| until <= now) {
            self.config.paused_until = None;
            self.save();
            changed = true;
        }

        let mut snapshot = SystemSnapshot::new(now);
        snapshot.lid_closed = self.overrides.lid_closed.unwrap_or_else(|| self.sensors.lid_closed());
        snapshot.on_ac_power = self.overrides.on_ac_power.unwrap_or_else(|| self.sensors.on_ac_power());
        if !self.config.rules.is_empty() {
            self.sensors.fill_processes(&mut snapshot);
        }

        let decision = evaluate(&self.config, &snapshot);
        let hold = Hold {
            system: decision.prevent_system_sleep,
            display: decision.prevent_display_sleep,
            reason: decision.holding_names(),
        };
        if hold != self.held {
            match self.keep.apply(&hold) {
                Ok(()) => self.held = hold,
                Err(e) => log_error(&format!("keep-awake backend failed: {e}")),
            }
        }
        if decision != self.decision {
            self.decision = decision;
            changed = true;
        }
        self.last_snapshot = Some(snapshot);
        self.write_status(now);
        changed
    }

    /// Releases everything (quit).
    pub fn shutdown(&mut self, now: OffsetDateTime) {
        let none = Hold::default();
        if self.keep.apply(&none).is_ok() {
            self.held = none;
        }
        self.decision = Decision::none(DecisionState::Disabled);
        self.write_status(now);
    }

    /// Applies a command, re-evaluates and returns the resulting status.
    pub fn handle(&mut self, command: Command, now: OffsetDateTime) -> Response {
        let message = match command {
            Command::Status => String::new(),
            Command::Pause { minutes } => {
                self.update(|c| c.paused_until = Some(now + Duration::minutes(i64::from(minutes))));
                String::new()
            }
            Command::PauseUntilTomorrow => {
                self.update(|c| c.paused_until = Some(PauseOption::UntilTomorrowMorning.end(now)));
                String::new()
            }
            Command::Resume => {
                self.update(|c| c.paused_until = None);
                String::new()
            }
            Command::Enable => {
                self.update(|c| c.enabled = true);
                String::new()
            }
            Command::Disable => {
                self.update(|c| c.enabled = false);
                String::new()
            }
            Command::SetLanguage { value } => {
                let value = value.filter(|v| v == "pt" || v == "en");
                self.update(|c| c.language = value);
                String::new()
            }
            Command::SetNeverWithLidClosed { value } => {
                self.update(|c| c.never_with_lid_closed = value);
                String::new()
            }
            Command::SimulateLid { closed } => {
                self.overrides.lid_closed = closed;
                String::new()
            }
            Command::SimulatePower { on_ac } => {
                self.overrides.on_ac_power = on_ac;
                String::new()
            }
            Command::AddRule { rule } => {
                let mut added = false;
                self.update(|c| added = c.add(rule));
                if added {
                    String::new()
                } else {
                    "rule already exists".to_owned()
                }
            }
            Command::UpdateRule { rule } => {
                self.update(|c| {
                    if let Some(slot) = c.rules.iter_mut().find(|r| r.id == rule.id) {
                        *slot = rule.normalized();
                    }
                });
                String::new()
            }
            Command::RemoveRule { id } => {
                self.update(|c| c.rules.retain(|r| r.id != id));
                String::new()
            }
            Command::Import { path, options } => match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let names = importer::parse_list(&text);
                    let rules = importer::rules_for(&names, options, |_| None);
                    let mut added = 0;
                    self.update(|c| added = importer::merge(rules, c));
                    format!("{added} rule(s) imported")
                }
                Err(e) => return self.reply(false, format!("{path}: {e}"), now),
            },
        };
        self.tick(now);
        self.reply(true, message, now)
    }

    /// Like [`Self::handle`] for imports whose names may resolve to apps
    /// (the resolver is platform specific).
    pub fn import_with(
        &mut self,
        text: &str,
        options: importer::ImportOptions,
        resolve: impl Fn(&str) -> Option<importer::ResolvedApp>,
        now: OffsetDateTime,
    ) -> Response {
        let rules = importer::rules_for(&importer::parse_list(text), options, resolve);
        let mut added = 0;
        self.update(|c| added = importer::merge(rules, c));
        self.tick(now);
        self.reply(true, format!("{added} rule(s) imported"), now)
    }

    fn reply(&mut self, ok: bool, message: String, now: OffsetDateTime) -> Response {
        Response {
            ok,
            message,
            status: Some(self.status(now)),
        }
    }

    /// Rules (enabled or not) that match what is running now, for live status dots.
    pub fn matching_rule_ids(&self) -> Vec<uuid::Uuid> {
        let Some(snapshot) = &self.last_snapshot else {
            return Vec::new();
        };
        self.config
            .rules
            .iter()
            .filter(|r| crate::engine::matches(r, snapshot))
            .map(|r| r.id)
            .collect()
    }

    /// Current status report.
    pub fn status(&self, now: OffsetDateTime) -> StatusReport {
        let snapshot = self.last_snapshot.clone().unwrap_or_else(|| SystemSnapshot::new(now));
        StatusReport {
            enabled: self.config.enabled,
            paused: self.config.is_paused(now),
            paused_until: self.config.paused_until.filter(|u| *u > now),
            holding_system_sleep: self.held.system,
            holding_display_sleep: self.held.display,
            active_rules: self.decision.active_labels.clone(),
            lid_closed: snapshot.lid_closed,
            on_ac_power: snapshot.on_ac_power,
            summary: self.summary(),
            updated_at: now,
        }
    }

    /// One-line status in the UI language, with local times.
    pub fn summary(&self) -> String {
        let offset = self
            .last_snapshot
            .as_ref()
            .map(|s| s.now.offset())
            .unwrap_or(time::UtcOffset::UTC);
        self.decision
            .summary(self.lang().strings(), |t| format_hm(t.to_offset(offset)))
    }

    fn update(&mut self, change: impl FnOnce(&mut AppConfig)) {
        let mut copy = self.config.clone();
        change(&mut copy);
        if copy != self.config {
            self.config = copy;
            self.save();
        }
    }

    fn save(&mut self) {
        match self.store.save(&self.config) {
            Ok(()) => self.known_mtime = self.store.modified(),
            Err(e) => log_error(&format!("could not save rules: {e}")),
        }
    }

    /// Picks up hand edits to rules.json without a restart.
    fn reload_if_edited(&mut self) -> bool {
        let mtime = self.store.modified();
        if mtime == self.known_mtime {
            return false;
        }
        self.known_mtime = mtime;
        match self.store.load() {
            Ok(config) if config != self.config => {
                self.config = config;
                true
            }
            Ok(_) => false,
            Err(e) => {
                log_error(&format!("invalid rules.json, keeping current rules: {e}"));
                false
            }
        }
    }

    fn write_status(&mut self, now: OffsetDateTime) {
        let report = self.status(now);
        if self.last_status.as_ref().is_some_and(|last| report.same_as(last)) {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(&report) {
            if let Err(e) = write_atomic(&self.store.status_path(), &json) {
                log_error(&format!("could not write status.json: {e}"));
            }
        }
        self.last_status = Some(report);
    }
}

/// `HH:MM`.
pub fn format_hm(t: OffsetDateTime) -> String {
    t.format(format_description!("[hour]:[minute]")).unwrap_or_default()
}

fn log_error(message: &str) {
    eprintln!("caffeinate: {message}");
}
