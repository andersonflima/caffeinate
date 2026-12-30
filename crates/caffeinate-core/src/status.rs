use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Snapshot written to `status.json` and returned to `caffeinatectl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusReport {
    pub enabled: bool,
    pub paused: bool,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub paused_until: Option<OffsetDateTime>,
    pub holding_system_sleep: bool,
    pub holding_display_sleep: bool,
    pub active_rules: Vec<String>,
    pub lid_closed: bool,
    pub on_ac_power: bool,
    pub summary: String,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl StatusReport {
    /// Same report ignoring `updated_at` (avoids rewriting an unchanged file).
    pub fn same_as(&self, other: &StatusReport) -> bool {
        StatusReport {
            updated_at: other.updated_at,
            ..self.clone()
        } == *other
    }
}
