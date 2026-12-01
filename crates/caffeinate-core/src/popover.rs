//! Behavior of the tray popover: which actions keep it open (toggles) and
//! which close it (navigation, pauses, quit, focus loss). Shared by the app on
//! every OS and tested without a UI.

use crate::command::Command;
use crate::rule::Rule;
use uuid::Uuid;

/// Something the user does in (or around) the popover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopoverAction {
    /// Master on/off switch.
    ToggleEnabled,
    /// A rule's checkbox.
    ToggleRule(Uuid),
    /// "Open at login" switch.
    ToggleAutostart,
    Pause30,
    Pause60,
    PauseTomorrow,
    Resume,
    /// "Rules…" opens the settings window.
    OpenRules,
    Quit,
    /// Click outside / focus lost.
    Blur,
    Escape,
}

impl PopoverAction {
    /// Toggles keep the popover open so several can be changed in a row;
    /// everything that navigates or ends the interaction closes it.
    pub fn keeps_open(&self) -> bool {
        matches!(self, Self::ToggleEnabled | Self::ToggleRule(_) | Self::ToggleAutostart)
    }

    /// The configuration change this action makes, given the current rules.
    pub fn command(&self, enabled: bool, rules: &[Rule]) -> Option<Command> {
        match self {
            Self::ToggleEnabled => Some(if enabled { Command::Disable } else { Command::Enable }),
            Self::ToggleRule(id) => {
                let mut rule = rules.iter().find(|r| r.id == *id)?.clone();
                rule.enabled = !rule.enabled;
                Some(Command::UpdateRule { rule })
            }
            Self::Pause30 => Some(Command::Pause { minutes: 30 }),
            Self::Pause60 => Some(Command::Pause { minutes: 60 }),
            Self::PauseTomorrow => Some(Command::PauseUntilTomorrow),
            Self::Resume => Some(Command::Resume),
            Self::ToggleAutostart | Self::OpenRules | Self::Quit | Self::Blur | Self::Escape => None,
        }
    }
}

/// Open/closed state of the popover.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Popover {
    pub open: bool,
}

impl Popover {
    pub fn show(&mut self) {
        self.open = true;
    }

    /// Applies an action; returns whether the popover is still open.
    pub fn apply(&mut self, action: &PopoverAction) -> bool {
        if !action.keeps_open() {
            self.open = false;
        }
        self.open
    }
}
