use caffeinate_core::popover::{Popover, PopoverAction};
use caffeinate_core::{AppConfig, ConfigStore, Controller, Hold, KeepAwake, Lang, Rule, Sensors, SystemSnapshot};
use time::macros::datetime;

struct NoKeep;
impl KeepAwake for NoKeep {
    fn apply(&mut self, _: &Hold) -> Result<(), String> {
        Ok(())
    }
}
struct NoSensors;
impl Sensors for NoSensors {
    fn lid_closed(&mut self) -> bool {
        false
    }
    fn on_ac_power(&mut self) -> bool {
        true
    }
    fn fill_processes(&mut self, _: &mut SystemSnapshot) {}
}

/// Drives the popover like a user: several toggles in a row, each persisted,
/// popover open the whole time; then a navigating action closes it.
#[test]
fn several_toggles_keep_the_popover_open_and_persist_each_change() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = ConfigStore::new(dir.path());
    let rules = vec![Rule::process("claude"), Rule::process("codex"), Rule::process("cargo")];
    let ids: Vec<_> = rules.iter().map(|r| r.id).collect();
    store
        .save(&AppConfig {
            rules,
            ..AppConfig::default()
        })
        .expect("save");
    let mut ctl = Controller::new(store.clone(), NoKeep, NoSensors, Lang::Pt);
    let now = datetime!(2026-12-01 10:00 -3);

    let mut popover = Popover::default();
    popover.show();
    let sequence = [
        PopoverAction::ToggleRule(ids[0]),
        PopoverAction::ToggleRule(ids[1]),
        PopoverAction::ToggleEnabled,
        PopoverAction::ToggleRule(ids[2]),
        PopoverAction::ToggleEnabled,
        PopoverAction::ToggleRule(ids[0]),
    ];
    let mut expected_rules = [true, true, true];
    let mut expected_enabled = true;
    for action in &sequence {
        let command = action
            .command(ctl.config().enabled, &ctl.config().rules)
            .expect("toggle has a command");
        assert!(ctl.handle(command, now).ok);
        match action {
            PopoverAction::ToggleRule(id) => {
                let i = ids.iter().position(|x| x == id).expect("id");
                expected_rules[i] = !expected_rules[i];
            }
            PopoverAction::ToggleEnabled => expected_enabled = !expected_enabled,
            _ => unreachable!(),
        }
        assert!(popover.apply(action), "{action:?} must keep the popover open");

        let on_disk = store.load().expect("persisted");
        assert_eq!(on_disk.enabled, expected_enabled, "after {action:?}");
        assert_eq!(
            on_disk.rules.iter().map(|r| r.enabled).collect::<Vec<_>>(),
            expected_rules,
            "after {action:?}"
        );
    }
    assert_eq!(expected_rules, [true, false, false]);

    // Negative control: navigation, pause, quit and focus loss close it.
    for closing in [
        PopoverAction::OpenRules,
        PopoverAction::Pause30,
        PopoverAction::PauseTomorrow,
        PopoverAction::Resume,
        PopoverAction::Quit,
        PopoverAction::Blur,
        PopoverAction::Escape,
    ] {
        let mut p = Popover::default();
        p.show();
        assert!(!p.apply(&closing), "{closing:?} must close the popover");
    }
}

#[test]
fn toggling_an_unknown_rule_does_nothing() {
    let action = PopoverAction::ToggleRule(uuid::Uuid::nil());
    assert_eq!(action.command(true, &[Rule::process("claude")]), None);
}
