use crate::config::AppConfig;
use crate::i18n::Strings;
use crate::rule::{Rule, RuleKind};
use crate::snapshot::SystemSnapshot;
use serde::Serialize;
use time::OffsetDateTime;

/// Why the engine reached its decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state", content = "until")]
pub enum DecisionState {
    Disabled,
    #[serde(with = "time::serde::rfc3339")]
    Paused(OffsetDateTime),
    LidClosed,
    /// Some rules matched, but all of them are AC-only and the machine is on battery.
    OnBattery,
    Idle,
    Holding,
}

/// What the app should hold right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub state: DecisionState,
    pub prevent_system_sleep: bool,
    pub prevent_display_sleep: bool,
    /// Rules currently keeping the machine awake.
    pub active_rules: Vec<Rule>,
    /// Rules that match but wait for AC power.
    pub waiting_for_ac: Vec<Rule>,
}

impl Decision {
    pub fn none(state: DecisionState) -> Self {
        Self {
            state,
            prevent_system_sleep: false,
            prevent_display_sleep: false,
            active_rules: Vec::new(),
            waiting_for_ac: Vec::new(),
        }
    }

    /// One-line status in the given language; `time` formats pause ends.
    pub fn summary(&self, s: &Strings, time: impl Fn(OffsetDateTime) -> String) -> String {
        let names = |rules: &[Rule]| {
            rules
                .iter()
                .map(|r| r.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        match &self.state {
            DecisionState::Disabled => s.status_disabled.to_owned(),
            DecisionState::Paused(until) => s.status_paused_until.replace("{time}", &time(*until)),
            DecisionState::LidClosed => s.status_lid_closed.to_owned(),
            DecisionState::OnBattery => s
                .status_on_battery
                .replace("{names}", &names(&self.waiting_for_ac)),
            DecisionState::Idle => s.status_idle.to_owned(),
            DecisionState::Holding => s
                .status_holding
                .replace("{names}", &names(&self.active_rules)),
        }
    }
}

fn normalize_exe_name(name: &str) -> String {
    let lower = name.to_lowercase();
    lower
        .strip_suffix(".exe")
        .map(str::to_owned)
        .unwrap_or(lower)
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// True when `rule` matches something in `snapshot` (ignores `enabled`).
pub fn matches(rule: &Rule, snapshot: &SystemSnapshot) -> bool {
    match rule.kind {
        RuleKind::App => {
            let by_bundle = rule
                .bundle_id
                .as_deref()
                .filter(|id| !id.is_empty())
                .is_some_and(|id| snapshot.running_bundle_ids.contains(&id.to_lowercase()));
            let by_path = rule
                .app_path
                .as_deref()
                .filter(|p| !p.is_empty())
                .is_some_and(|path| {
                    let wanted = normalize_path(path);
                    let prefix = format!("{wanted}/");
                    snapshot
                        .processes
                        .iter()
                        .filter_map(|p| p.exe.as_deref())
                        .any(|exe| {
                            let exe = normalize_path(exe);
                            exe == wanted || exe.starts_with(&prefix)
                        })
                });
            by_bundle || by_path
        }
        RuleKind::Process => {
            let Some(wanted) = rule.process_name.as_deref().filter(|n| !n.is_empty()) else {
                return false;
            };
            let wanted = normalize_exe_name(wanted);
            snapshot.processes.iter().any(|p| {
                normalize_exe_name(&p.name) == wanted && (!rule.require_terminal || p.has_terminal)
            })
        }
    }
}

/// Pure decision: config + snapshot in, decision out.
pub fn evaluate(config: &AppConfig, snapshot: &SystemSnapshot) -> Decision {
    if !config.enabled {
        return Decision::none(DecisionState::Disabled);
    }
    if let Some(until) = config.paused_until.filter(|until| *until > snapshot.now) {
        return Decision::none(DecisionState::Paused(until));
    }
    if config.never_with_lid_closed && snapshot.lid_closed {
        return Decision::none(DecisionState::LidClosed);
    }

    let (active, waiting): (Vec<Rule>, Vec<Rule>) = config
        .rules
        .iter()
        .filter(|r| r.enabled && matches(r, snapshot))
        .cloned()
        .partition(|r| !r.only_on_ac || snapshot.on_ac_power);

    if active.is_empty() {
        let state = if waiting.is_empty() {
            DecisionState::Idle
        } else {
            DecisionState::OnBattery
        };
        return Decision {
            waiting_for_ac: waiting,
            ..Decision::none(state)
        };
    }
    Decision {
        state: DecisionState::Holding,
        prevent_system_sleep: true,
        prevent_display_sleep: active.iter().any(|r| r.prevent_display_sleep),
        active_rules: active,
        waiting_for_ac: waiting,
    }
}
