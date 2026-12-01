use caffeinate_core::{
    evaluate, AppConfig, Decision, DecisionState, Lang, ObservedProcess, Rule, SystemSnapshot,
};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-12-01 10:00 -3);

fn terminal() -> Rule {
    Rule::app("Terminal", Some("com.apple.Terminal"), None)
}

fn claude() -> Rule {
    Rule::process("claude")
}

fn config(rules: Vec<Rule>) -> AppConfig {
    AppConfig {
        rules,
        ..AppConfig::default()
    }
}

fn tty(name: &str) -> ObservedProcess {
    ObservedProcess::new(name, true)
}

#[test]
fn app_rule_matches_running_bundle_case_insensitively() {
    let snap = SystemSnapshot::new(NOW).with_bundles(["COM.APPLE.TERMINAL"]);
    let d = evaluate(&config(vec![terminal()]), &snap);
    assert_eq!(
        (d.state, d.prevent_system_sleep, d.prevent_display_sleep),
        (DecisionState::Holding, true, false)
    );
}

#[test]
fn negative_control_nothing_running_holds_nothing() {
    let snap = SystemSnapshot::new(NOW)
        .with_bundles(["com.example.other"])
        .with_processes(vec![tty("claudex")]);
    assert_eq!(
        evaluate(&config(vec![terminal(), claude()]), &snap),
        Decision::none(DecisionState::Idle)
    );
}

#[test]
fn app_rule_matches_by_executable_path_on_any_os() {
    let ghostty = Rule::app("Ghostty", None, Some("/Applications/Ghostty.app"));
    let mac = SystemSnapshot::new(NOW).with_processes(vec![ObservedProcess::new("ghostty", false)
        .with_exe("/Applications/Ghostty.app/Contents/MacOS/ghostty")]);
    assert_eq!(
        evaluate(&config(vec![ghostty.clone()]), &mac).state,
        DecisionState::Holding
    );

    let win_rule = Rule::app("Code", None, Some(r"C:\Program Files\VS Code\Code.exe"));
    let win =
        SystemSnapshot::new(NOW)
            .with_processes(vec![ObservedProcess::new("Code.exe", true)
                .with_exe(r"c:\program files\vs code\Code.exe")]);
    assert_eq!(
        evaluate(&config(vec![win_rule]), &win).state,
        DecisionState::Holding
    );

    let prefix_only = SystemSnapshot::new(NOW)
        .with_processes(vec![
            ObservedProcess::new("x", false).with_exe("/Applications/Ghostty.app.bak/x")
        ]);
    assert_eq!(
        evaluate(&config(vec![ghostty]), &prefix_only).state,
        DecisionState::Idle
    );
}

#[test]
fn disabled_rule_is_ignored() {
    let mut rule = terminal();
    rule.enabled = false;
    let snap = SystemSnapshot::new(NOW).with_bundles(["com.apple.Terminal"]);
    assert_eq!(
        evaluate(&config(vec![rule]), &snap).state,
        DecisionState::Idle
    );
}

#[test]
fn process_rule_requires_terminal_by_default() {
    let daemon =
        SystemSnapshot::new(NOW).with_processes(vec![ObservedProcess::new("claude", false)]);
    assert_eq!(
        evaluate(&config(vec![claude()]), &daemon).state,
        DecisionState::Idle
    );
    let interactive = SystemSnapshot::new(NOW).with_processes(vec![tty("Claude")]);
    assert_eq!(
        evaluate(&config(vec![claude()]), &interactive).state,
        DecisionState::Holding
    );
    let mut any = claude();
    any.require_terminal = false;
    assert_eq!(
        evaluate(&config(vec![any]), &daemon).state,
        DecisionState::Holding
    );
}

#[test]
fn process_rule_ignores_exe_suffix_on_windows() {
    let snap = SystemSnapshot::new(NOW).with_processes(vec![tty("CLAUDE.EXE")]);
    assert_eq!(
        evaluate(&config(vec![claude()]), &snap).state,
        DecisionState::Holding
    );
}

#[test]
fn display_sleep_only_when_an_active_rule_asks_for_it() {
    let mut display = terminal();
    display.prevent_display_sleep = true;
    let snap = SystemSnapshot::new(NOW)
        .with_bundles(["com.apple.Terminal"])
        .with_processes(vec![tty("claude")]);
    assert!(evaluate(&config(vec![display, claude()]), &snap).prevent_display_sleep);
    assert!(!evaluate(&config(vec![terminal(), claude()]), &snap).prevent_display_sleep);
}

#[test]
fn master_switch_off_holds_nothing() {
    let snap = SystemSnapshot::new(NOW).with_bundles(["com.apple.Terminal"]);
    let cfg = AppConfig {
        enabled: false,
        ..config(vec![terminal()])
    };
    assert_eq!(
        evaluate(&cfg, &snap),
        Decision::none(DecisionState::Disabled)
    );
}

#[test]
fn pause_holds_nothing_until_it_expires() {
    let until = NOW + Duration::minutes(1);
    let cfg = AppConfig {
        paused_until: Some(until),
        ..config(vec![terminal()])
    };
    let at = |t| SystemSnapshot::new(t).with_bundles(["com.apple.Terminal"]);
    assert_eq!(
        evaluate(&cfg, &at(NOW)),
        Decision::none(DecisionState::Paused(until))
    );
    assert_eq!(evaluate(&cfg, &at(until)).state, DecisionState::Holding);
    assert_eq!(
        evaluate(&cfg, &at(until + Duration::seconds(1))).state,
        DecisionState::Holding
    );
}

#[test]
fn lid_closed_releases_only_when_option_is_on() {
    let snap = SystemSnapshot::new(NOW)
        .with_bundles(["com.apple.Terminal"])
        .lid_closed(true);
    assert_eq!(
        evaluate(&config(vec![terminal()]), &snap),
        Decision::none(DecisionState::LidClosed)
    );
    let off = AppConfig {
        never_with_lid_closed: false,
        ..config(vec![terminal()])
    };
    assert_eq!(evaluate(&off, &snap).state, DecisionState::Holding);
}

#[test]
fn ac_only_rules_wait_on_battery() {
    let mut ac = claude();
    ac.only_on_ac = true;
    let procs = vec![tty("claude")];

    let battery = evaluate(
        &config(vec![ac.clone()]),
        &SystemSnapshot::new(NOW)
            .with_processes(procs.clone())
            .on_ac(false),
    );
    assert_eq!(
        (battery.state, battery.prevent_system_sleep),
        (DecisionState::OnBattery, false)
    );
    assert_eq!(battery.waiting_for_ac.len(), 1);

    let plugged = evaluate(
        &config(vec![ac.clone()]),
        &SystemSnapshot::new(NOW)
            .with_processes(procs.clone())
            .on_ac(true),
    );
    assert_eq!(plugged.state, DecisionState::Holding);

    let mixed_snap = SystemSnapshot::new(NOW)
        .with_bundles(["com.apple.Terminal"])
        .with_processes(procs)
        .on_ac(false);
    let mixed = evaluate(&config(vec![ac, terminal()]), &mixed_snap);
    assert_eq!(
        mixed
            .active_rules
            .iter()
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>(),
        ["Terminal"]
    );
}

#[test]
fn precedence_is_disabled_then_pause_then_lid() {
    let until = NOW + Duration::minutes(10);
    let snap = SystemSnapshot::new(NOW)
        .with_bundles(["com.apple.Terminal"])
        .lid_closed(true);
    let both = AppConfig {
        enabled: false,
        paused_until: Some(until),
        ..config(vec![terminal()])
    };
    assert_eq!(evaluate(&both, &snap).state, DecisionState::Disabled);
    let paused = AppConfig {
        paused_until: Some(until),
        ..config(vec![terminal()])
    };
    assert_eq!(evaluate(&paused, &snap).state, DecisionState::Paused(until));
}

#[test]
fn summary_is_localized_and_names_active_rules() {
    let snap = SystemSnapshot::new(NOW)
        .with_bundles(["com.apple.Terminal"])
        .with_processes(vec![tty("claude")]);
    let d = evaluate(&config(vec![terminal(), claude()]), &snap);
    assert_eq!(
        d.summary(Lang::Pt.strings(), |_| String::new()),
        "Acordado por: Terminal, claude"
    );
    assert_eq!(
        d.summary(Lang::En.strings(), |_| String::new()),
        "Kept awake by: Terminal, claude"
    );
}
