use crate::config::AppConfig;
use crate::rule::Rule;
use serde::{Deserialize, Serialize};

/// An installed or running app that matches an executable name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedApp {
    pub name: String,
    #[serde(rename = "bundleID")]
    pub bundle_id: Option<String>,
    pub path: Option<String>,
}

/// Options applied to every rule created by an import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    pub prevent_display_sleep: bool,
    pub only_on_ac: bool,
    pub require_terminal: bool,
    /// Map names to apps first. Off = every name becomes a process rule
    /// (for CLIs whose name collides with an app, e.g. `claude`).
    pub resolve_apps: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            prevent_display_sleep: false,
            only_on_ac: false,
            require_terminal: true,
            resolve_apps: true,
        }
    }
}

pub const MAX_ENTRIES: usize = 100;
pub const MAX_NAME_LEN: usize = 64;

/// Parses a plain list of process names: one per line, `#` comments, no paths.
pub fn parse_list(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    text.lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|name| {
            !name.is_empty() && name.len() <= MAX_NAME_LEN && !name.contains(['/', '\\'])
        })
        .filter(|name| seen.insert(name.to_lowercase()))
        .take(MAX_ENTRIES)
        .map(str::to_owned)
        .collect()
}

/// Builds rules for `names`: app rules for names `resolve` maps to an app,
/// process rules for the rest.
pub fn rules_for(
    names: &[String],
    options: ImportOptions,
    resolve: impl Fn(&str) -> Option<ResolvedApp>,
) -> Vec<Rule> {
    names
        .iter()
        .map(|name| {
            let mut rule = match options.resolve_apps.then(|| resolve(name)).flatten() {
                Some(app) => Rule::app(&app.name, app.bundle_id.as_deref(), app.path.as_deref()),
                None => {
                    let mut rule = Rule::process(name);
                    rule.require_terminal = options.require_terminal;
                    rule
                }
            };
            rule.prevent_display_sleep = options.prevent_display_sleep;
            rule.only_on_ac = options.only_on_ac;
            rule
        })
        .collect()
}

/// Merges `rules` into `config`, skipping targets already present. Returns how many were added.
pub fn merge(rules: Vec<Rule>, config: &mut AppConfig) -> usize {
    rules
        .into_iter()
        .filter(|rule| config.add(rule.clone()))
        .count()
}
