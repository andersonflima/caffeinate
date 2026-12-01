//! Serializable snapshot of the app state for the tray menu and the window.

use caffeinate_core::controller::format_hm;
use caffeinate_core::{AppConfig, Controller, DecisionState, KeepAwake, Lang, Sensors, Strings};
use serde::Serialize;
use time::OffsetDateTime;

/// Which tray glyph to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrayState {
    Holding,
    Idle,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub config: AppConfig,
    pub summary: String,
    pub tray: TrayState,
    pub paused: bool,
    pub paused_until: Option<String>,
    pub holding_system: bool,
    pub holding_display: bool,
    pub lid_closed: bool,
    pub on_ac_power: bool,
    /// Rules matching something running now (live status dots).
    pub matching: Vec<uuid::Uuid>,
    /// Label per matching rule (the terminals running, for "Any terminal").
    pub matching_labels: std::collections::HashMap<uuid::Uuid, String>,
    /// Rules keeping the machine awake right now.
    pub active: Vec<uuid::Uuid>,
    /// Configured interface language (`None` = system).
    pub language: Option<String>,
    /// An app rule targets a terminal app and there is no "Any terminal" rule.
    pub suggest_any_terminal: bool,
    pub rules_path: String,
    /// `rules_path` with the home directory shown as `~`.
    pub rules_path_display: String,
    pub platform: &'static str,
    #[serde(skip)]
    pub lang: Lang,
}

impl View {
    pub fn empty(lang: Lang) -> Self {
        Self {
            config: AppConfig::default(),
            summary: String::new(),
            tray: TrayState::Idle,
            paused: false,
            paused_until: None,
            holding_system: false,
            holding_display: false,
            lid_closed: false,
            on_ac_power: true,
            matching: Vec::new(),
            matching_labels: Default::default(),
            active: Vec::new(),
            language: None,
            suggest_any_terminal: false,
            rules_path: String::new(),
            rules_path_display: String::new(),
            platform: std::env::consts::OS,
            lang,
        }
    }

    pub fn build<K: KeepAwake, S: Sensors>(controller: &Controller<K, S>, now: OffsetDateTime) -> Self {
        let status = controller.status(now);
        let tray = match controller.decision().state {
            DecisionState::Holding => TrayState::Holding,
            DecisionState::Disabled | DecisionState::Paused(_) => TrayState::Paused,
            DecisionState::Idle | DecisionState::LidClosed | DecisionState::OnBattery => TrayState::Idle,
        };
        Self {
            config: controller.config().clone(),
            summary: status.summary,
            tray,
            paused: status.paused,
            paused_until: status.paused_until.map(|t| format_hm(t.to_offset(now.offset()))),
            holding_system: status.holding_system_sleep,
            holding_display: status.holding_display_sleep,
            lid_closed: status.lid_closed,
            on_ac_power: status.on_ac_power,
            matching: controller.matching_rule_ids(),
            matching_labels: controller.matching_labels().into_iter().collect(),
            active: controller.active_rule_ids(),
            language: controller.config().language.clone(),
            suggest_any_terminal: suggest_any_terminal(controller.config()),
            rules_path: controller.store().rules_path().to_string_lossy().into_owned(),
            rules_path_display: tilde(&controller.store().rules_path()),
            platform: std::env::consts::OS,
            lang: controller.lang(),
        }
    }

    pub fn strings(&self) -> &'static Strings {
        self.lang.strings()
    }
}

/// Shows paths under the home directory as `~/…`.
fn tilde(path: &std::path::Path) -> String {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from);
    match home.and_then(|home| path.strip_prefix(home).ok().map(|rest| rest.to_path_buf())) {
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    }
}

fn suggest_any_terminal(config: &AppConfig) -> bool {
    use caffeinate_core::rule::{file_stem, RuleKind};
    let has_any = config.rules.iter().any(|r| r.kind == RuleKind::AnyTerminal);
    !has_any
        && config.rules.iter().any(|r| {
            r.kind == RuleKind::App
                && caffeinate_core::terminals::find(
                    r.bundle_id.as_deref(),
                    r.app_path.as_deref().map(file_stem).as_deref(),
                )
                .is_some()
        })
}
