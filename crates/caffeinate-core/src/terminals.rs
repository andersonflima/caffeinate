//! "Any terminal": known terminal emulators on each OS, matched by macOS
//! bundle id or by executable name.

use crate::snapshot::SystemSnapshot;

/// A terminal emulator: display name, macOS bundle ids, executable names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terminal {
    pub name: &'static str,
    pub bundle_ids: &'static [&'static str],
    /// Lower-case executable names (no `.exe`).
    pub executables: &'static [&'static str],
}

const fn t(name: &'static str, bundle_ids: &'static [&'static str], executables: &'static [&'static str]) -> Terminal {
    Terminal {
        name,
        bundle_ids,
        executables,
    }
}

/// macOS, Windows and Linux terminals. Windows console hosts (`conhost`) are
/// deliberately absent: they also back invisible background console programs.
pub const TERMINALS: &[Terminal] = &[
    t("Terminal", &["com.apple.Terminal"], &[]),
    t("iTerm2", &["com.googlecode.iterm2"], &["iterm2"]),
    t("Ghostty", &["com.mitchellh.ghostty"], &["ghostty"]),
    t("Warp", &["dev.warp.Warp-Stable", "dev.warp.Warp"], &["warp-terminal"]),
    t("kitty", &["net.kovidgoyal.kitty"], &["kitty"]),
    t("Alacritty", &["org.alacritty", "io.alacritty"], &["alacritty"]),
    t("WezTerm", &["com.github.wez.wezterm"], &["wezterm-gui"]),
    t("Hyper", &["co.zeit.hyper"], &["hyper"]),
    t("Tabby", &["org.tabby"], &["tabby"]),
    t("Rio", &["com.raphaelamorim.rio"], &["rio"]),
    t("Windows Terminal", &[], &["windowsterminal"]),
    t("PowerShell", &[], &["powershell", "pwsh"]),
    t("Command Prompt", &[], &["cmd"]),
    t("GNOME Terminal", &[], &["gnome-terminal-server"]),
    t("Console", &[], &["kgx"]),
    t("Konsole", &[], &["konsole"]),
    t("Ptyxis", &[], &["ptyxis"]),
    t("Xfce Terminal", &[], &["xfce4-terminal"]),
    t("Tilix", &[], &["tilix"]),
    t("Terminator", &[], &["terminator"]),
    t("foot", &[], &["foot"]),
    t("xterm", &[], &["xterm"]),
];

fn exe_name(name: &str) -> String {
    let lower = name.to_lowercase();
    lower.strip_suffix(".exe").map(str::to_owned).unwrap_or(lower)
}

/// The terminal a bundle id or executable name belongs to.
pub fn find(bundle_id: Option<&str>, executable: Option<&str>) -> Option<&'static Terminal> {
    let bundle = bundle_id.map(str::to_lowercase);
    let exe = executable.map(exe_name);
    TERMINALS.iter().find(|term| {
        bundle
            .as_deref()
            .is_some_and(|b| term.bundle_ids.iter().any(|id| id.to_lowercase() == b))
            || exe.as_deref().is_some_and(|e| term.executables.contains(&e))
    })
}

/// Names of the terminals running in `snapshot`, deduplicated, in table order.
pub fn running(snapshot: &SystemSnapshot) -> Vec<&'static str> {
    TERMINALS
        .iter()
        .filter(|term| {
            term.bundle_ids
                .iter()
                .any(|id| snapshot.running_bundle_ids.contains(&id.to_lowercase()))
                || snapshot
                    .processes
                    .iter()
                    .any(|p| term.executables.contains(&exe_name(&p.name).as_str()))
        })
        .map(|term| term.name)
        .collect()
}
