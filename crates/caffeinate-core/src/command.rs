use crate::importer::ImportOptions;
use crate::rule::Rule;
use crate::status::StatusReport;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Longest pause accepted from automation (7 days).
pub const MAX_PAUSE_MINUTES: u32 = 7 * 24 * 60;

/// Requests accepted by the running app (local socket, URL scheme, UI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub enum Command {
    Pause {
        minutes: u32,
    },
    PauseUntilTomorrow,
    Resume,
    Enable,
    Disable,
    Status,
    /// Import a list of process names from a local file.
    Import {
        path: String,
        options: ImportOptions,
    },
    /// Diagnostic override of the lid sensor (`None` = real sensor).
    SimulateLid {
        closed: Option<bool>,
    },
    /// Diagnostic override of the power source (`None` = real sensor).
    SimulatePower {
        on_ac: Option<bool>,
    },
    /// `"pt"`, `"en"` or `None` (follow the system).
    SetLanguage {
        value: Option<String>,
    },
    SetNeverWithLidClosed {
        value: bool,
    },
    AddRule {
        rule: Rule,
    },
    UpdateRule {
        rule: Rule,
    },
    RemoveRule {
        id: Uuid,
    },
}

/// Reply to a [`Command`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub ok: bool,
    pub message: String,
    pub status: Option<StatusReport>,
}

impl Command {
    /// Parses a `caffeinate://` URL. Only the safe subset is reachable from
    /// URLs (any web page can open one): pause, resume, on, off.
    ///
    /// ```
    /// use caffeinate_core::Command;
    /// assert_eq!(Command::from_url("caffeinate://pause?minutes=120"), Some(Command::Pause { minutes: 120 }));
    /// assert_eq!(Command::from_url("caffeinate://resume"), Some(Command::Resume));
    /// assert_eq!(Command::from_url("caffeinate://pause?minutes=0"), None);
    /// ```
    pub fn from_url(input: &str) -> Option<Command> {
        let url = url::Url::parse(input).ok()?;
        if !url.scheme().eq_ignore_ascii_case(crate::URL_SCHEME) {
            return None;
        }
        let action = url
            .host_str()
            .filter(|h| !h.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| url.path().trim_matches('/').to_owned())
            .to_lowercase();
        let query = |key: &str| {
            url.query_pairs()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v.into_owned())
        };

        match action.as_str() {
            "pause" => {
                if query("until").is_some_and(|v| v.eq_ignore_ascii_case("tomorrow")) {
                    return Some(Command::PauseUntilTomorrow);
                }
                let minutes = match query("minutes") {
                    Some(v) => v.parse::<u32>().ok()?,
                    None => 30,
                };
                Self::pause(minutes)
            }
            "resume" => Some(Command::Resume),
            "enable" | "on" => Some(Command::Enable),
            "disable" | "off" => Some(Command::Disable),
            _ => None,
        }
    }

    /// A validated pause (1 minute to 7 days).
    pub fn pause(minutes: u32) -> Option<Command> {
        (1..=MAX_PAUSE_MINUTES)
            .contains(&minutes)
            .then_some(Command::Pause { minutes })
    }
}
