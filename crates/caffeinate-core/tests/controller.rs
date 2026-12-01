use caffeinate_core::{
    Command, ConfigStore, Controller, Hold, ImportOptions, KeepAwake, Lang, ObservedProcess, Rule, Sensors,
    SystemSnapshot,
};
use std::cell::RefCell;
use std::rc::Rc;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const NOW: OffsetDateTime = datetime!(2026-12-01 10:00 -3);

/// Records every hold applied, like `pmset -g assertions` would show.
#[derive(Clone, Default)]
struct FakeKeepAwake(Rc<RefCell<Vec<Hold>>>);

impl KeepAwake for FakeKeepAwake {
    fn apply(&mut self, hold: &Hold) -> Result<(), String> {
        self.0.borrow_mut().push(hold.clone());
        Ok(())
    }
}

impl FakeKeepAwake {
    fn current(&self) -> Hold {
        self.0.borrow().last().cloned().unwrap_or_default()
    }
}

#[derive(Clone, Default)]
struct World {
    lid_closed: bool,
    on_battery: bool,
    bundles: Vec<String>,
    processes: Vec<ObservedProcess>,
}

#[derive(Clone, Default)]
struct FakeSensors(Rc<RefCell<World>>);

impl Sensors for FakeSensors {
    fn lid_closed(&mut self) -> bool {
        self.0.borrow().lid_closed
    }
    fn on_ac_power(&mut self) -> bool {
        !self.0.borrow().on_battery
    }
    fn fill_processes(&mut self, snapshot: &mut SystemSnapshot) {
        let world = self.0.borrow();
        snapshot.running_bundle_ids = world.bundles.iter().map(|b| b.to_lowercase()).collect();
        snapshot.processes = world.processes.clone();
    }
}

struct Rig {
    _dir: tempfile::TempDir,
    store: ConfigStore,
    keep: FakeKeepAwake,
    world: FakeSensors,
    ctl: Controller<FakeKeepAwake, FakeSensors>,
}

fn rig(rules: Vec<Rule>) -> Rig {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = ConfigStore::new(dir.path());
    let config = caffeinate_core::AppConfig {
        rules,
        ..Default::default()
    };
    store.save(&config).expect("save");
    let keep = FakeKeepAwake::default();
    let world = FakeSensors::default();
    let ctl = Controller::new(store.clone(), keep.clone(), world.clone(), Lang::Pt);
    Rig {
        _dir: dir,
        store,
        keep,
        world,
        ctl,
    }
}

fn calculator() -> Rule {
    Rule::app("Calculadora", Some("com.apple.calculator"), None)
}

#[test]
fn opening_the_app_holds_and_quitting_releases() {
    let mut r = rig(vec![calculator()]);
    r.ctl.tick(NOW);
    assert!(!r.keep.current().system, "nothing open yet");

    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    r.ctl.tick(NOW);
    assert_eq!(
        r.keep.current(),
        Hold {
            system: true,
            display: false,
            reason: "Calculadora".into()
        }
    );

    r.world.0.borrow_mut().bundles.clear();
    r.ctl.tick(NOW);
    assert!(!r.keep.current().system);
}

#[test]
fn backend_is_called_only_when_the_hold_changes() {
    let mut r = rig(vec![calculator()]);
    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    for _ in 0..5 {
        r.ctl.tick(NOW);
    }
    assert_eq!(r.keep.0.borrow().len(), 1);
}

#[test]
fn pause_releases_and_expiry_resumes() {
    let mut r = rig(vec![calculator()]);
    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    r.ctl.tick(NOW);
    let reply = r.ctl.handle(Command::Pause { minutes: 30 }, NOW);
    assert!(reply.ok);
    assert!(!r.keep.current().system);
    assert!(reply.status.expect("status").paused);

    r.ctl.tick(NOW + Duration::minutes(31));
    assert!(r.keep.current().system, "pause expired");
    assert_eq!(
        r.store.load().expect("load").paused_until,
        None,
        "expired pause is cleared on disk"
    );
}

#[test]
fn resume_cancels_a_pause() {
    let mut r = rig(vec![calculator()]);
    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    r.ctl.handle(Command::Pause { minutes: 120 }, NOW);
    assert!(!r.keep.current().system);
    r.ctl.handle(Command::Resume, NOW);
    assert!(r.keep.current().system);
}

#[test]
fn closing_the_lid_releases_and_opening_restores() {
    let mut r = rig(vec![calculator()]);
    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    r.ctl.tick(NOW);
    r.world.0.borrow_mut().lid_closed = true;
    r.ctl.tick(NOW);
    assert!(!r.keep.current().system);
    r.world.0.borrow_mut().lid_closed = false;
    r.ctl.tick(NOW);
    assert!(r.keep.current().system);
}

#[test]
fn lid_override_wins_over_sensor() {
    let mut r = rig(vec![calculator()]);
    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    r.ctl.handle(Command::SimulateLid { closed: Some(true) }, NOW);
    assert!(!r.keep.current().system);
    r.ctl.handle(Command::SimulateLid { closed: None }, NOW);
    assert!(r.keep.current().system);
}

#[test]
fn ac_only_rule_releases_on_battery() {
    let mut rule = Rule::process("claude");
    rule.only_on_ac = true;
    rule.prevent_display_sleep = true;
    let mut r = rig(vec![rule]);
    r.world
        .0
        .borrow_mut()
        .processes
        .push(ObservedProcess::new("claude", true));
    r.ctl.tick(NOW);
    assert_eq!((r.keep.current().system, r.keep.current().display), (true, true));
    r.world.0.borrow_mut().on_battery = true;
    r.ctl.tick(NOW);
    assert!(!r.keep.current().system);
}

#[test]
fn disable_and_shutdown_release() {
    let mut r = rig(vec![calculator()]);
    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    r.ctl.handle(Command::Disable, NOW);
    assert!(!r.keep.current().system);
    r.ctl.handle(Command::Enable, NOW);
    assert!(r.keep.current().system);
    r.ctl.shutdown(NOW);
    assert!(!r.keep.current().system);
}

#[test]
fn hand_edits_to_rules_json_are_picked_up() {
    let mut r = rig(vec![]);
    r.world
        .0
        .borrow_mut()
        .processes
        .push(ObservedProcess::new("claude", true));
    r.ctl.tick(NOW);
    assert!(!r.keep.current().system);
    // Ensure a different mtime even on coarse filesystems.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    std::fs::write(
        r.store.rules_path(),
        r#"{"rules":[{"kind":"process","processName":"claude"}]}"#,
    )
    .expect("write");
    r.ctl.tick(NOW);
    assert!(r.keep.current().system);
    assert_eq!(r.ctl.config().rules[0].name, "claude");
}

#[test]
fn status_json_is_written() {
    let mut r = rig(vec![calculator()]);
    r.ctl.handle(Command::Pause { minutes: 5 }, NOW);
    let status: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(r.store.status_path()).expect("status")).expect("json");
    assert_eq!(status["paused"], true);
    assert_eq!(status["summary"], "Pausado até 10:05");
}

#[test]
fn import_resolves_apps_and_skips_duplicates() {
    let mut r = rig(vec![Rule::process("kitty")]);
    let reply = r.ctl.import_with(
        "ghostty\nkitty\n# comment\n",
        ImportOptions {
            prevent_display_sleep: true,
            ..Default::default()
        },
        |name| {
            (name == "ghostty").then(|| caffeinate_core::ResolvedApp {
                name: "Ghostty".into(),
                bundle_id: Some("com.mitchellh.ghostty".into()),
                path: None,
            })
        },
        NOW,
    );
    assert_eq!(reply.message, "1 rule(s) imported");
    assert_eq!(r.ctl.config().rules.len(), 2);
    assert!(r.ctl.config().rules[1].prevent_display_sleep);
}

#[test]
fn rules_without_ids_get_stable_ids_persisted() {
    let mut r = rig(vec![]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    std::fs::write(
        r.store.rules_path(),
        r#"{"rules":[{"kind":"process","processName":"claude"}]}"#,
    )
    .expect("write");
    r.ctl.tick(NOW);
    let first = r.ctl.config().rules[0].id;
    let on_disk = std::fs::read_to_string(r.store.rules_path()).expect("read");
    assert!(on_disk.contains(&first.to_string()), "generated id saved back");
    r.ctl.tick(NOW);
    assert_eq!(r.ctl.config().rules[0].id, first, "id stable across ticks");
    assert_eq!(r.store.load().expect("load").rules[0].id, first, "and across loads");
}

#[test]
fn language_setting_overrides_the_system_and_can_return_to_it() {
    let mut r = rig(vec![]);
    assert_eq!(r.ctl.lang(), Lang::Pt, "system language from the rig");
    r.ctl.handle(
        Command::SetLanguage {
            value: Some("en".into()),
        },
        NOW,
    );
    assert_eq!(r.ctl.lang(), Lang::En);
    assert_eq!(
        r.store.load().expect("load").language.as_deref(),
        Some("en"),
        "persisted"
    );
    assert_eq!(r.ctl.status(NOW).summary, "Nothing preventing sleep");
    r.ctl.handle(
        Command::SetLanguage {
            value: Some("klingon".into()),
        },
        NOW,
    );
    assert_eq!(r.ctl.lang(), Lang::Pt, "invalid values fall back to the system");
    r.ctl.handle(Command::SetLanguage { value: None }, NOW);
    assert_eq!(r.store.load().expect("load").language, None);
}

#[test]
fn active_rule_ids_are_only_rules_holding_now() {
    let calc = calculator();
    let mut idle = Rule::process("claude");
    idle.name = "Claude Code".into();
    let mut r = rig(vec![calc.clone(), idle.clone()]);
    r.world.0.borrow_mut().bundles.push("com.apple.calculator".into());
    r.ctl.tick(NOW);
    let active = r.ctl.active_rule_ids();
    assert_eq!(active.len(), 1);
    assert_eq!(
        r.ctl
            .config()
            .rules
            .iter()
            .find(|x| x.id == active[0])
            .map(|x| x.name.as_str()),
        Some("Calculadora")
    );
    r.ctl.handle(Command::Pause { minutes: 10 }, NOW);
    assert!(r.ctl.active_rule_ids().is_empty(), "paused: matching but not holding");
    assert_eq!(r.ctl.matching_rule_ids().len(), 1, "still running");
}
