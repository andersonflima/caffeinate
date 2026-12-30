use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// What a rule watches for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleKind {
    /// A desktop app: matched by macOS bundle identifier and/or by the path of
    /// its executable (or `.app` bundle) among running processes.
    App,
    /// A command-line process, matched by executable name (case-insensitive).
    Process,
    /// Any known terminal emulator (see `terminals`).
    AnyTerminal,
}

fn yes() -> bool {
    true
}

/// One condition that keeps the computer awake while it holds.
///
/// Every field except `kind` has a default, so a hand-edited `rules.json`
/// only needs what matters, e.g. `{"kind": "process", "processName": "claude"}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    pub kind: RuleKind,
    /// Name shown in menus. Defaults to the process name, bundle id or path.
    #[serde(default)]
    pub name: String,
    /// macOS bundle identifier (app rules).
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "bundleID")]
    pub bundle_id: Option<String>,
    /// Path of the `.app` bundle (macOS) or executable (Windows/Linux) (app rules).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_path: Option<String>,
    /// Executable name (process rules), without path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_name: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Also keep the display on (otherwise only idle system sleep is prevented).
    #[serde(default)]
    pub prevent_display_sleep: bool,
    /// Only hold while on AC power.
    #[serde(default, rename = "onlyOnAC")]
    pub only_on_ac: bool,
    /// Process rules: only count processes attached to a terminal (TTY), so
    /// background daemons with the same name do not keep the computer awake.
    /// On Windows "terminal" means a console host or shell among its ancestors.
    #[serde(default = "yes")]
    pub require_terminal: bool,
}

impl Rule {
    /// A process rule for `name` with default options.
    pub fn process(name: &str) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind: RuleKind::Process,
            name: name.to_owned(),
            bundle_id: None,
            app_path: None,
            process_name: Some(name.to_owned()),
            enabled: true,
            prevent_display_sleep: false,
            only_on_ac: false,
            require_terminal: true,
        }
    }

    /// An app rule.
    pub fn app(name: &str, bundle_id: Option<&str>, app_path: Option<&str>) -> Self {
        Self {
            kind: RuleKind::App,
            bundle_id: bundle_id.map(str::to_owned),
            app_path: app_path.map(str::to_owned),
            process_name: None,
            ..Self::process(name)
        }
    }

    /// The "Any terminal" rule.
    pub fn any_terminal() -> Self {
        Self {
            kind: RuleKind::AnyTerminal,
            name: "Any terminal".to_owned(),
            process_name: None,
            ..Self::process("")
        }
    }

    /// Fills `name` when a hand-edited rule left it empty.
    pub fn normalized(mut self) -> Self {
        if self.name.trim().is_empty() {
            self.name = self
                .process_name
                .clone()
                .or_else(|| self.bundle_id.clone())
                .or_else(|| self.app_path.as_deref().map(file_stem))
                .unwrap_or_else(|| {
                    if self.kind == RuleKind::AnyTerminal {
                        "Any terminal"
                    } else {
                        "?"
                    }
                    .to_owned()
                });
        }
        self
    }

    /// True when both rules describe the same target (ignoring options).
    pub fn same_target(&self, other: &Rule) -> bool {
        if self.kind != other.kind {
            return false;
        }
        let eq = |a: &Option<String>, b: &Option<String>| match (a, b) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        };
        match self.kind {
            RuleKind::Process => eq(&self.process_name, &other.process_name),
            RuleKind::App => eq(&self.bundle_id, &other.bundle_id) || eq(&self.app_path, &other.app_path),
            RuleKind::AnyTerminal => true,
        }
    }
}

/// Last path component without extension (`/Applications/Foo.app` -> `Foo`).
pub fn file_stem(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_owned(),
        _ => base.to_owned(),
    }
}
