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
    /// What each active rule shows people, in the same order ("Ghostty" for "Any terminal").
    pub active_labels: Vec<String>,
    /// Rules that match but wait for AC power.
    pub waiting_for_ac: Vec<Rule>,
}

impl Decision {
    /// Active labels without repeats ("Ghostty" from both an app rule and "Any terminal").
    pub fn holding_names(&self) -> String {
        let mut seen = std::collections::HashSet::new();
        let names: Vec<&str> = self
            .active_labels
            .iter()
            .flat_map(|l| l.split(", "))
            .filter(|n| seen.insert(n.to_string()))
            .collect();
        names.join(", ")
    }

    pub fn none(state: DecisionState) -> Self {
        Self {
            state,
            prevent_system_sleep: false,
            prevent_display_sleep: false,
            active_rules: Vec::new(),
            active_labels: Vec::new(),
            waiting_for_ac: Vec::new(),
        }
    }

    /// One-line status in the given language; `time` formats pause ends.
    pub fn summary(&self, s: &Strings, time: impl Fn(OffsetDateTime) -> String) -> String {
        let names = |rules: &[Rule]| rules.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", ");
        match &self.state {
            DecisionState::Disabled => s.status_disabled.to_owned(),
            DecisionState::Paused(until) => s.status_paused_until.replace("{time}", &time(*until)),
            DecisionState::LidClosed => s.status_lid_closed.to_owned(),
            DecisionState::OnBattery => s.status_on_battery.replace("{names}", &names(&self.waiting_for_ac)),
            DecisionState::Idle => s.status_idle.to_owned(),
            DecisionState::Holding => s.status_holding.replace("{names}", &self.holding_names()),
        }
    }
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// True when `rule` matches something in `snapshot` (ignores `enabled`).
pub fn matches(rule: &Rule, snapshot: &SystemSnapshot) -> bool {
    match_label(rule, snapshot).is_some()
}

/// What a matching rule shows people: its name, or for "Any terminal" the
/// terminals actually running ("Ghostty"). `None` when it does not match.
pub fn match_label(rule: &Rule, snapshot: &SystemSnapshot) -> Option<String> {
    if rule.kind == RuleKind::AnyTerminal {
        let running = crate::terminals::running(snapshot);
        return (!running.is_empty()).then(|| running.join(", "));
    }
    matches_target(rule, snapshot).then(|| rule.name.clone())
}

fn matches_target(rule: &Rule, snapshot: &SystemSnapshot) -> bool {
    match rule.kind {
        RuleKind::AnyTerminal => !crate::terminals::running(snapshot).is_empty(),
        RuleKind::App => {
            let by_bundle = rule
                .bundle_id
                .as_deref()
                .filter(|id| !id.is_empty())
                .is_some_and(|id| snapshot.running_bundle_ids.contains(&id.to_lowercase()));
            let by_path = rule.app_path.as_deref().filter(|p| !p.is_empty()).is_some_and(|path| {
                let wanted = normalize_path(path);
                let prefix = format!("{wanted}/");
                snapshot.processes.iter().filter_map(|p| p.exe.as_deref()).any(|exe| {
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
            let wanted = crate::programs::normalize(wanted);
            snapshot.processes.iter().any(|p| {
                (crate::programs::normalize(&p.name) == wanted
                    || p.exe.as_deref().is_some_and(|e| {
                        crate::programs::normalize(e.rsplit(['/', '\\']).next().unwrap_or(e)) == wanted
                    })
                    || p.script
                        .as_deref()
                        .is_some_and(|s| crate::programs::normalize(s) == wanted))
                    && (!rule.require_terminal || p.has_terminal)
            })
        }
    }
}

/// A matching rule and what it shows people.
type Labeled = (Rule, String);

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

    let (active, waiting): (Vec<Labeled>, Vec<Labeled>) = config
        .rules
        .iter()
        .filter(|r| r.enabled)
        .filter_map(|r| match_label(r, snapshot).map(|label| (r.clone(), label)))
        .partition(|(r, _)| !r.only_on_ac || snapshot.on_ac_power);
    let waiting: Vec<Rule> = waiting.into_iter().map(|(r, _)| r).collect();
    let (active, active_labels): (Vec<Rule>, Vec<String>) = active.into_iter().unzip();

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
        active_labels,
        waiting_for_ac: waiting,
    }
}
