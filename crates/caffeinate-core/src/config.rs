use crate::rule::Rule;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use time::OffsetDateTime;

fn yes() -> bool {
    true
}

fn one() -> u32 {
    1
}

/// Everything persisted in `rules.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "one")]
    pub version: u32,
    /// Master switch.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Never hold anything while the lid is closed.
    #[serde(default = "yes")]
    pub never_with_lid_closed: bool,
    /// While set and in the future, nothing is held.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub paused_until: Option<OffsetDateTime>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Interface language: `"pt"`, `"en"` or absent to follow the system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            enabled: true,
            never_with_lid_closed: true,
            paused_until: None,
            rules: Vec::new(),
            language: None,
        }
    }
}

impl AppConfig {
    pub fn is_paused(&self, now: OffsetDateTime) -> bool {
        self.paused_until.is_some_and(|until| until > now)
    }

    /// Adds `rule` unless one for the same target exists. Returns whether it was added.
    pub fn add(&mut self, rule: Rule) -> bool {
        if self.rules.iter().any(|r| r.same_target(&rule)) {
            return false;
        }
        self.rules.push(rule.normalized());
        true
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let mut config: AppConfig = serde_json::from_str(json)?;
        config.rules = config.rules.into_iter().map(Rule::normalized).collect();
        Ok(config)
    }

    /// True when some rule in `json` has no `id` (hand-written). Such files
    /// are saved back right after loading so ids stay stable across reloads.
    pub fn json_lacks_ids(json: &str) -> bool {
        serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("rules").and_then(|r| r.as_array()).cloned())
            .is_some_and(|rules| rules.iter().any(|r| r.get("id").is_none()))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("rules.json: {0}")]
    Json(#[from] serde_json::Error),
}

/// Reads and writes `rules.json` (pretty-printed) so it stays easy to edit.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    dir: PathBuf,
}

impl ConfigStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// `~/Library/Application Support/Caffeinate` (macOS), `%APPDATA%\Caffeinate`
    /// (Windows), `$XDG_CONFIG_HOME/Caffeinate` (Linux).
    /// `CAFFEINATE_DATA_DIR` overrides it (tests, screenshots, portable use).
    pub fn default_dir() -> PathBuf {
        if let Some(dir) = std::env::var_os("CAFFEINATE_DATA_DIR").filter(|d| !d.is_empty()) {
            return PathBuf::from(dir);
        }
        dirs::config_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join(crate::APP_NAME)
    }

    pub fn default_store() -> Self {
        Self::new(Self::default_dir())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn rules_path(&self) -> PathBuf {
        self.dir.join("rules.json")
    }

    pub fn status_path(&self) -> PathBuf {
        self.dir.join("status.json")
    }

    pub fn modified(&self) -> Option<SystemTime> {
        std::fs::metadata(self.rules_path()).and_then(|m| m.modified()).ok()
    }

    pub fn load(&self) -> Result<AppConfig, StoreError> {
        let text = std::fs::read_to_string(self.rules_path())?;
        let config = AppConfig::from_json(&text)?;
        if AppConfig::json_lacks_ids(&text) {
            // Persist the generated ids; otherwise every reload would mint new ones.
            self.save(&config)?;
        }
        Ok(config)
    }

    /// Loads, or creates the file with defaults when it does not exist.
    pub fn load_or_create(&self) -> Result<AppConfig, StoreError> {
        match self.load() {
            Err(StoreError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                let config = AppConfig::default();
                self.save(&config)?;
                Ok(config)
            }
            other => other,
        }
    }

    pub fn save(&self, config: &AppConfig) -> Result<(), StoreError> {
        write_atomic(&self.rules_path(), &serde_json::to_string_pretty(config)?)
    }
}

/// Writes through a temporary file + rename so readers never see half a file.
pub fn write_atomic(path: &Path, contents: &str) -> Result<(), StoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
