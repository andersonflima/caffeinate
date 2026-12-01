//! Linux: logind (lid), sysfs (power supply), procfs (controlling terminal)
//! and freedesktop `.desktop` entries.

use crate::apps::AppCandidate;
use std::path::{Path, PathBuf};

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login1Manager {
    #[zbus(property)]
    fn lid_closed(&self) -> zbus::Result<bool>;
}

/// logind `LidClosed`; false when logind is unavailable.
pub fn lid_closed() -> bool {
    let read = || -> zbus::Result<bool> {
        let conn = zbus::blocking::Connection::system()?;
        Login1ManagerProxyBlocking::new(&conn)?.lid_closed()
    };
    read().unwrap_or(false)
}

/// Reads `/sys/class/power_supply`: on AC when any `Mains` supply is online,
/// or when there is no `Mains` supply at all (desktops, VMs).
pub fn on_ac_power() -> bool {
    on_ac_power_in(Path::new("/sys/class/power_supply"))
}

pub fn on_ac_power_in(root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(root) else {
        return true;
    };
    let read = |dir: &Path, file: &str| {
        std::fs::read_to_string(dir.join(file))
            .map(|s| s.trim().to_owned())
            .ok()
    };
    let mains: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|dir| read(dir, "type").as_deref() == Some("Mains"))
        .collect();
    mains.is_empty()
        || mains
            .iter()
            .any(|dir| read(dir, "online").as_deref() == Some("1"))
}

/// `tty_nr` (field 7 of `/proc/<pid>/stat`) is non-zero with a controlling terminal.
pub fn has_terminal(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .as_deref()
        .and_then(tty_nr)
        .is_some_and(|tty| tty != 0)
}

/// Parses `tty_nr` from a stat line (the command name may contain spaces/parens).
pub fn tty_nr(stat: &str) -> Option<i64> {
    let after = &stat[stat.rfind(')')? + 1..];
    after.split_whitespace().nth(4)?.parse().ok()
}

fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(data) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))
    {
        dirs.push(data.join("applications"));
    }
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    dirs
}

/// Parses the `[Desktop Entry]` group of a `.desktop` file.
pub fn parse_desktop_entry(text: &str) -> Option<(String, String)> {
    let mut in_entry = false;
    let (mut name, mut exec, mut hidden) = (None, None, false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        match line.split_once('=') {
            Some(("Name", v)) if name.is_none() => name = Some(v.trim().to_owned()),
            Some(("Exec", v)) => exec = Some(v.trim().to_owned()),
            Some(("NoDisplay", v)) | Some(("Hidden", v)) if v.trim() == "true" => hidden = true,
            Some(("Type", v)) if v.trim() != "Application" => hidden = true,
            _ => {}
        }
    }
    if hidden {
        return None;
    }
    let program = exec?
        .split_whitespace()
        .find(|token| !token.contains('=') && *token != "env")?
        .trim_matches('"')
        .to_owned();
    Some((name?, program))
}

fn which(program: &str) -> Option<String> {
    if program.contains('/') {
        return Some(program.to_owned());
    }
    std::env::var_os("PATH")?
        .to_string_lossy()
        .split(':')
        .map(|dir| Path::new(dir).join(program))
        .find(|path| path.is_file())
        .map(|path| {
            std::fs::canonicalize(&path)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned()
        })
}

pub fn installed_apps() -> Vec<AppCandidate> {
    desktop_dirs()
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|text| parse_desktop_entry(&text))
        .filter_map(|(name, program)| {
            Some(AppCandidate {
                name,
                bundle_id: None,
                path: which(&program)?,
                running: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tty_nr_handles_names_with_spaces() {
        let stat = "1234 (my (odd) proc) S 1 1234 1234 34816 1234 4194304";
        assert_eq!(tty_nr(stat), Some(34816));
        assert_eq!(tty_nr("1 (systemd) S 0 1 1 0 -1"), Some(0));
    }

    #[test]
    fn desktop_entry_extracts_name_and_program() {
        let text = "[Desktop Entry]\nType=Application\nName=Firefox\nName[pt]=Raposa\nExec=env MOZ=1 firefox %u\n[Desktop Action new]\nExec=firefox --new\n";
        assert_eq!(
            parse_desktop_entry(text),
            Some(("Firefox".into(), "firefox".into()))
        );
        assert_eq!(
            parse_desktop_entry("[Desktop Entry]\nName=x\nExec=x\nNoDisplay=true\n"),
            None
        );
    }

    #[test]
    fn power_supply_detection() {
        let root = std::env::temp_dir().join(format!("caffeinate-ps-{}", std::process::id()));
        let ac = root.join("AC");
        let bat = root.join("BAT0");
        std::fs::create_dir_all(&ac).expect("ac");
        std::fs::create_dir_all(&bat).expect("bat");
        std::fs::write(bat.join("type"), "Battery\n").expect("w");
        assert!(on_ac_power_in(&root), "no Mains supply = desktop = AC");
        std::fs::write(ac.join("type"), "Mains\n").expect("w");
        std::fs::write(ac.join("online"), "0\n").expect("w");
        assert!(!on_ac_power_in(&root));
        std::fs::write(ac.join("online"), "1\n").expect("w");
        assert!(on_ac_power_in(&root));
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
