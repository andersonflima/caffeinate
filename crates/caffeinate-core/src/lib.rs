//! Platform-independent core of Caffeinate: rules, the decision engine, the
//! persisted configuration, pause presets, the automation protocol shared by
//! the tray app, the `caffeinatectl` CLI and the `caffeinate://` URL scheme,
//! and the controller that ties them to OS backends through traits.

pub mod command;
pub mod config;
pub mod controller;
pub mod engine;
pub mod i18n;
pub mod importer;
#[cfg(feature = "ipc")]
pub mod ipc;
pub mod pause;
pub mod popover;
pub mod programs;
pub mod rule;
pub mod snapshot;
pub mod status;
pub mod terminals;

pub use command::{Command, Response};
pub use config::{AppConfig, ConfigStore};
pub use controller::{Controller, Hold, KeepAwake, Overrides, Sensors};
pub use engine::{evaluate, matches, Decision, DecisionState};
pub use i18n::{Lang, Strings};
pub use importer::{ImportOptions, ResolvedApp};
pub use pause::PauseOption;
pub use rule::{Rule, RuleKind};
pub use snapshot::{ObservedProcess, SystemSnapshot};
pub use status::StatusReport;

/// Display name of the app.
pub const APP_NAME: &str = "Caffeinate";
/// URL scheme handled by the app.
pub const URL_SCHEME: &str = "caffeinate";
/// Name of the local socket the app listens on for `caffeinatectl`.
pub const SOCKET_NAME: &str = "caffeinate-tray.sock";
