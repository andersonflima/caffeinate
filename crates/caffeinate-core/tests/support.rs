use caffeinate_core::importer::parse_list;
use caffeinate_core::{AppConfig, Command, Lang, PauseOption, RuleKind};
use time::macros::datetime;

#[test]
fn parses_process_lists_with_comments_duplicates_and_paths() {
    let text =
        "# header\nghostty\n  Terminal   # trailing\n\nGHOSTTY\n/bin/evil\nC:\\evil\nkitty\n";
    assert_eq!(parse_list(text), ["ghostty", "Terminal", "kitty"]);
}

#[test]
fn pause_until_tomorrow_ends_at_seven_local_next_day() {
    let end = PauseOption::UntilTomorrowMorning.end(datetime!(2026-12-01 23:50 -3));
    assert_eq!(end, datetime!(2026-12-02 07:00 -3));
    assert_eq!(
        PauseOption::ThirtyMinutes.end(datetime!(2026-12-01 23:50 -3)),
        datetime!(2026-12-02 00:20 -3)
    );
}

#[test]
fn url_scheme_accepts_only_the_safe_subset() {
    assert_eq!(
        Command::from_url("caffeinate://pause?minutes=120"),
        Some(Command::Pause { minutes: 120 })
    );
    assert_eq!(
        Command::from_url("CAFFEINATE://pause"),
        Some(Command::Pause { minutes: 30 })
    );
    assert_eq!(
        Command::from_url("caffeinate://pause?until=tomorrow"),
        Some(Command::PauseUntilTomorrow)
    );
    assert_eq!(
        Command::from_url("caffeinate://resume"),
        Some(Command::Resume)
    );
    assert_eq!(
        Command::from_url("caffeinate://off"),
        Some(Command::Disable)
    );
    assert_eq!(Command::from_url("caffeinate://on"), Some(Command::Enable));
    // Negative controls
    assert_eq!(Command::from_url("caffeinate://pause?minutes=0"), None);
    assert_eq!(Command::from_url("caffeinate://pause?minutes=99999"), None);
    assert_eq!(Command::from_url("caffeinate://pause?minutes=abc"), None);
    assert_eq!(Command::from_url("caffeinate://simulate?lid=closed"), None);
    assert_eq!(
        Command::from_url("caffeinate://import?file=/etc/passwd"),
        None
    );
    assert_eq!(Command::from_url("other://resume"), None);
}

#[test]
fn ipc_commands_round_trip_as_json() {
    let cmd = Command::Pause { minutes: 120 };
    let json = serde_json::to_string(&cmd).expect("json");
    assert_eq!(json, r#"{"cmd":"pause","minutes":120}"#);
    assert_eq!(serde_json::from_str::<Command>(&json).expect("parse"), cmd);
}

#[test]
fn reads_minimal_and_legacy_rules_files() {
    let minimal = AppConfig::from_json(r#"{"rules":[{"kind":"process","processName":"claude"}]}"#)
        .expect("parse");
    assert!(minimal.enabled && minimal.never_with_lid_closed);
    assert_eq!(minimal.rules[0].name, "claude");
    assert!(minimal.rules[0].require_terminal);

    // Format written by the earlier Swift prototype (same schema).
    let legacy = AppConfig::from_json(
        r#"{"enabled":true,"neverWithLidClosed":true,"pausedUntil":"2026-12-01T08:53:31Z","version":1,
            "rules":[{"appPath":"/Applications/Ghostty.app","bundleID":"com.mitchellh.ghostty","enabled":true,
            "id":"0B5D3C55-2D47-4B39-9E4B-6A4F5E3C2B10","kind":"app","name":"Ghostty","onlyOnAC":false,
            "preventDisplaySleep":true,"requireTerminal":true}]}"#,
    )
    .expect("legacy");
    assert_eq!(legacy.rules[0].kind, RuleKind::App);
    assert_eq!(
        legacy.rules[0].bundle_id.as_deref(),
        Some("com.mitchellh.ghostty")
    );
    assert!(legacy.paused_until.is_some());
}

#[test]
fn example_rules_file_in_repo_is_valid() {
    let text = include_str!("../../../examples/rules.example.json");
    let config = AppConfig::from_json(text).expect("example");
    assert!(config.rules.len() >= 3);
}

#[test]
fn locale_selects_language() {
    assert_eq!(Lang::from_locale(Some("pt-BR")), Lang::Pt);
    assert_eq!(Lang::from_locale(Some("pt_PT")), Lang::Pt);
    assert_eq!(Lang::from_locale(Some("en-US")), Lang::En);
    assert_eq!(Lang::from_locale(None), Lang::En);
}
