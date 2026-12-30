use caffeinate_core::terminals::{find, running};
use caffeinate_core::{evaluate, AppConfig, DecisionState, Lang, ObservedProcess, Rule, RuleKind, SystemSnapshot};
use time::OffsetDateTime;

fn snap() -> SystemSnapshot {
    SystemSnapshot::new(OffsetDateTime::UNIX_EPOCH)
}

fn any_terminal_config() -> AppConfig {
    AppConfig {
        rules: vec![Rule::any_terminal()],
        ..AppConfig::default()
    }
}

#[test]
fn macos_terminals_match_by_bundle_id() {
    let s = snap().with_bundles(["com.mitchellh.ghostty"]);
    let d = evaluate(&any_terminal_config(), &s);
    assert_eq!(d.state, DecisionState::Holding);
    assert_eq!(d.active_labels, ["Ghostty"]);
    assert_eq!(
        d.summary(Lang::Pt.strings(), |_| String::new()),
        "Acordado por: Ghostty"
    );
}

#[test]
fn windows_terminals_match_by_executable() {
    let s = snap().with_processes(vec![
        ObservedProcess::new("WindowsTerminal.exe", false),
        ObservedProcess::new("pwsh.exe", true),
    ]);
    assert_eq!(running(&s), ["Windows Terminal", "PowerShell"]);
}

#[test]
fn linux_terminals_match_by_executable() {
    for (exe, name) in [
        ("gnome-terminal-server", "GNOME Terminal"),
        ("konsole", "Konsole"),
        ("ptyxis", "Ptyxis"),
        ("foot", "foot"),
        ("ghostty", "Ghostty"),
        ("wezterm-gui", "WezTerm"),
    ] {
        let s = snap().with_processes(vec![ObservedProcess::new(exe, false)]);
        assert_eq!(running(&s), [name], "{exe}");
    }
}

#[test]
fn negative_control_non_terminals_and_console_hosts_do_not_match() {
    let s = snap()
        .with_bundles(["com.apple.Safari", "com.apple.dt.Xcode"])
        .with_processes(vec![
            ObservedProcess::new("conhost.exe", false),
            ObservedProcess::new("zsh", true),
            ObservedProcess::new("terminal-notifier", false),
        ]);
    assert!(running(&s).is_empty());
    assert_eq!(evaluate(&any_terminal_config(), &s).state, DecisionState::Idle);
}

#[test]
fn several_terminals_are_all_named() {
    let s = snap().with_bundles(["com.apple.Terminal", "com.googlecode.iterm2"]);
    assert_eq!(evaluate(&any_terminal_config(), &s).active_labels, ["Terminal, iTerm2"]);
}

#[test]
fn find_recognizes_terminal_apps_for_the_suggestion() {
    assert_eq!(
        find(Some("COM.MITCHELLH.GHOSTTY"), None).map(|t| t.name),
        Some("Ghostty")
    );
    assert_eq!(find(None, Some("Alacritty.exe")).map(|t| t.name), Some("Alacritty"));
    assert_eq!(find(Some("com.apple.Safari"), Some("safari")), None);
}

#[test]
fn any_terminal_rule_round_trips_and_is_unique() {
    let mut config = AppConfig::default();
    assert!(config.add(Rule::any_terminal()));
    assert!(!config.add(Rule::any_terminal()), "only one Any terminal rule");
    let json = serde_json::to_string(&config).expect("json");
    assert!(json.contains(r#""kind":"anyTerminal""#));
    let back = AppConfig::from_json(&json).expect("parse");
    assert_eq!(back.rules[0].kind, RuleKind::AnyTerminal);
    let minimal = AppConfig::from_json(r#"{"rules":[{"kind":"anyTerminal"}]}"#).expect("minimal");
    assert_eq!(minimal.rules[0].name, "Any terminal");
}

#[test]
fn summary_does_not_repeat_a_terminal_matched_twice() {
    let config = AppConfig {
        rules: vec![
            Rule::app("Ghostty", Some("com.mitchellh.ghostty"), None),
            Rule::any_terminal(),
        ],
        ..AppConfig::default()
    };
    let s = snap().with_bundles(["com.mitchellh.ghostty"]);
    assert_eq!(
        evaluate(&config, &s).summary(Lang::En.strings(), |_| String::new()),
        "Kept awake by: Ghostty"
    );
}
