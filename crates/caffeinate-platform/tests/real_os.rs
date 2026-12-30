//! Integration tests against the real OS APIs. Run serially:
//! `cargo test -p caffeinate-platform --test real_os -- --test-threads=1`.
//! Set `CAFFEINATE_REQUIRE_OS_TESTS=1` (CI) to fail instead of skipping when
//! the OS service is unavailable (e.g. no logind on a container).

use caffeinate_core::{Hold, KeepAwake, Sensors, SystemSnapshot};
use caffeinate_platform::{OsKeepAwake, OsSensors};

fn hold(reason: &str, display: bool) -> Hold {
    Hold {
        system: true,
        display,
        reason: reason.to_owned(),
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn required() -> bool {
    std::env::var_os("CAFFEINATE_REQUIRE_OS_TESTS").is_some()
}

#[test]
fn sensors_read_the_machine_without_panicking() {
    let mut sensors = OsSensors::new();
    let lid = sensors.lid_closed();
    let ac = sensors.on_ac_power();
    let mut snapshot = SystemSnapshot::new(time::OffsetDateTime::now_utc());
    sensors.fill_processes(&mut snapshot);
    println!("lid_closed={lid} on_ac={ac} processes={}", snapshot.processes.len());
    let me = std::env::current_exe().expect("exe");
    let my_name = me.file_name().expect("name").to_string_lossy().to_lowercase();
    assert!(
        snapshot
            .processes
            .iter()
            .any(|p| p.name.to_lowercase() == my_name || my_name.starts_with(&p.name.to_lowercase())),
        "the test process itself must be listed"
    );
}

#[cfg(target_os = "macos")]
fn assertions() -> String {
    let out = std::process::Command::new("pmset")
        .args(["-g", "assertions"])
        .output()
        .expect("pmset");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[cfg(target_os = "macos")]
#[test]
fn macos_assertions_appear_and_release() {
    let reason = format!("it-{}", std::process::id());
    let mut keep = OsKeepAwake::new();
    keep.apply(&hold(&reason, true)).expect("apply");
    let held = assertions();
    let mine: Vec<&str> = held
        .lines()
        .filter(|l| l.contains(&format!("Caffeinate: {reason}")))
        .collect();
    println!("{}", mine.join("\n"));
    assert!(mine.iter().any(|l| l.contains("PreventUserIdleSystemSleep")));
    assert!(mine.iter().any(|l| l.contains("PreventUserIdleDisplaySleep")));

    keep.apply(&Hold::default()).expect("release");
    assert!(!assertions().contains(&format!("Caffeinate: {reason}")), "released");
}

#[cfg(windows)]
#[test]
fn windows_execution_state_is_set_and_cleared() {
    const ES_SYSTEM_REQUIRED: u32 = 0x1;
    let before = caffeinate_platform::execution_state().expect("CallNtPowerInformation");
    let mut keep = OsKeepAwake::new();
    keep.apply(&hold("it", false)).expect("apply");
    let during = caffeinate_platform::execution_state().expect("state");
    println!("execution state before={before:#x} during={during:#x}");
    if let Ok(out) = std::process::Command::new("powercfg").arg("/requests").output() {
        println!("{}", String::from_utf8_lossy(&out.stdout));
    }
    assert_ne!(
        during & ES_SYSTEM_REQUIRED,
        0,
        "ES_SYSTEM_REQUIRED must be set while holding"
    );
    keep.apply(&Hold::default()).expect("release");
    let after = caffeinate_platform::execution_state().expect("state");
    println!("after={after:#x}");
    assert_eq!(
        after & ES_SYSTEM_REQUIRED,
        before & ES_SYSTEM_REQUIRED,
        "restored after release"
    );
}

#[cfg(target_os = "linux")]
fn inhibitors() -> Option<String> {
    let out = std::process::Command::new("systemd-inhibit")
        .args(["--list", "--no-pager"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(target_os = "linux")]
#[test]
fn linux_logind_inhibitor_is_taken_and_released() {
    let reason = format!("it-{}", std::process::id());
    let mut keep = OsKeepAwake::new();
    if let Err(e) = keep.apply(&hold(&reason, false)) {
        assert!(!required(), "logind inhibit failed: {e}");
        eprintln!("skipped: logind unavailable ({e})");
        return;
    }
    let list = inhibitors().expect("systemd-inhibit --list");
    println!("{list}");
    assert!(list.contains(&format!("Caffeinate: {reason}")), "inhibitor listed");
    keep.apply(&Hold::default()).expect("release");
    let list = inhibitors().expect("systemd-inhibit --list");
    assert!(!list.contains(&format!("Caffeinate: {reason}")), "inhibitor released");
}

#[cfg(target_os = "linux")]
#[test]
fn linux_display_hold_falls_back_without_screensaver() {
    let mut keep = OsKeepAwake::new();
    match keep.apply(&hold("display-it", true)) {
        Ok(()) => println!("applied: {:?}", keep.applied()),
        Err(e) => {
            assert!(!required(), "{e}");
            eprintln!("skipped: {e}");
        }
    }
    keep.apply(&Hold::default()).expect("release");
}

#[test]
fn picker_lists_terminal_programs_without_titles_or_secrets() {
    let nodes = caffeinate_platform::process_tree();
    let programs = caffeinate_core::programs::running_programs(&nodes);
    for p in &programs {
        println!("{} [{}] x{} in {:?}", p.name, p.key, p.processes, p.terminals);
        assert!(!p.key.contains(['=', ' ', '/', '\\']), "suspicious key {}", p.key);
    }
}

#[test]
#[ignore = "diagnostic"]
fn dump_tty_nodes() {
    for n in caffeinate_platform::process_tree().iter().filter(|n| n.has_tty) {
        println!(
            "{} ppid={:?} name={:?} exe={:?} script={:?} term={:?}",
            n.pid, n.parent, n.name, n.exe, n.script, n.term_program
        );
    }
}
