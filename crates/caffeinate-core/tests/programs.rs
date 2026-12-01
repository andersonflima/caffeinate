use caffeinate_core::programs::{
    count_running, friendly_name, mark_console_descendants, program_key, rule_for, running_programs, script_name,
    suggestions, terminal_from_env, terminal_label, valid_name, Category, ProcessNode,
};
use caffeinate_core::{evaluate, AppConfig, DecisionState, ObservedProcess, SystemSnapshot};

fn node(pid: u32, parent: Option<u32>, name: &str, tty: bool) -> ProcessNode {
    ProcessNode {
        pid,
        parent,
        name: name.into(),
        exe: None,
        script: None,
        has_tty: tty,
        term_program: None,
    }
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Ghostty (macOS app) -> login -> zsh -> claude (+ its node helper) and cargo;
/// Terminal -> zsh -> claude; a background codex daemon without TTY.
fn mac_tree() -> Vec<ProcessNode> {
    let mut ghostty = node(10, Some(1), "ghostty", false);
    ghostty.exe = Some("/Applications/Ghostty.app/Contents/MacOS/ghostty".into());
    let mut terminal = node(20, Some(1), "Terminal", false);
    terminal.exe = Some("/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal".into());
    let mut gemini = node(16, Some(12), "node", true);
    gemini.script = Some("gemini".into());
    vec![
        ghostty,
        node(11, Some(10), "login", true),
        node(12, Some(11), "-zsh", true),
        node(13, Some(12), "claude", true),
        node(14, Some(13), "claude", true),
        node(15, Some(12), "cargo", true),
        gemini,
        terminal,
        node(21, Some(20), "zsh", true),
        node(22, Some(21), "claude", true),
        node(30, Some(1), "codex", false),
        node(31, Some(12), "my-tool", true),
    ]
}

#[test]
fn groups_programs_with_friendly_names_and_terminals() {
    let programs = running_programs(&mac_tree());
    let claude = programs.iter().find(|p| p.key == "claude").expect("claude listed");
    assert_eq!(claude.name, "Claude Code");
    assert_eq!(
        claude.processes, 2,
        "helper child of the same program is not counted twice"
    );
    assert_eq!(claude.terminals, ["Ghostty", "Terminal"]);
    assert_eq!(claude.category, Category::AiAgent);

    let gemini = programs
        .iter()
        .find(|p| p.key == "gemini")
        .expect("interpreter script detected");
    assert_eq!(gemini.name, "Gemini CLI");
}

#[test]
fn shells_terminals_and_daemons_are_not_offered() {
    let keys: Vec<String> = running_programs(&mac_tree()).into_iter().map(|p| p.key).collect();
    for hidden in ["zsh", "login", "ghostty", "terminal", "codex", "node"] {
        assert!(
            !keys.contains(&hidden.to_string()),
            "{hidden} must not be offered: {keys:?}"
        );
    }
}

#[test]
fn known_tools_come_first_and_unknown_ones_keep_their_name() {
    let programs = running_programs(&mac_tree());
    let last = programs.last().expect("non-empty");
    assert_eq!(
        (last.key.as_str(), last.name.as_str(), last.known),
        ("my-tool", "my-tool", false)
    );
    assert!(programs.iter().take(programs.len() - 1).all(|p| p.known));
}

#[test]
fn negative_control_empty_or_shell_only_tree_offers_nothing() {
    assert!(running_programs(&[]).is_empty());
    let shells = vec![
        node(1, None, "zsh", true),
        node(2, Some(1), "bash", true),
        node(3, Some(2), "tmux", true),
    ];
    assert!(running_programs(&shells).is_empty());
    let no_tty = vec![node(1, None, "claude", false)];
    assert!(running_programs(&no_tty).is_empty());
}

#[test]
fn interpreter_scripts_resolve_to_the_program() {
    assert_eq!(
        script_name("node", &args(&["node", "/usr/local/bin/gemini", "chat"])),
        Some("gemini".into())
    );
    assert_eq!(
        script_name(
            "node.exe",
            &args(&["node", "--max-old-space-size=4096", r"C:\npm\npm-cli.js", "i"])
        ),
        Some("npm".into())
    );
    assert_eq!(
        script_name("python3", &args(&["python3", "-m", "pip", "install", "x"])),
        Some("pip".into())
    );
    assert_eq!(script_name("node", &args(&["node"])), None, "REPL has no script");
    assert_eq!(
        script_name("cargo", &args(&["cargo", "build"])),
        None,
        "not an interpreter"
    );
    assert_eq!(program_key("node", Some("gemini")), "gemini");
    assert_eq!(program_key("CLAUDE.EXE", None), "claude");
}

#[test]
fn rules_from_programs_are_named_for_people_and_match_scripts() {
    let rule = rule_for("gemini");
    assert_eq!(
        (rule.name.as_str(), rule.process_name.as_deref()),
        ("Gemini CLI", Some("gemini"))
    );
    let snapshot = SystemSnapshot::new(time::OffsetDateTime::UNIX_EPOCH)
        .with_processes(vec![ObservedProcess::new("node", true).with_script("gemini")]);
    let config = AppConfig {
        rules: vec![rule],
        ..AppConfig::default()
    };
    assert_eq!(evaluate(&config, &snapshot).state, DecisionState::Holding);

    let other = SystemSnapshot::new(time::OffsetDateTime::UNIX_EPOCH)
        .with_processes(vec![ObservedProcess::new("node", true).with_script("vite")]);
    assert_eq!(evaluate(&config, &other).state, DecisionState::Idle, "negative control");
}

#[test]
fn friendly_names_fall_back_to_the_key() {
    assert_eq!(friendly_name("claude"), "Claude Code");
    assert_eq!(friendly_name("Cargo.exe"), "Cargo (Rust)");
    assert_eq!(friendly_name("zzz-unknown"), "zzz-unknown");
}

#[test]
fn windows_console_ancestry_marks_terminal_programs() {
    let mut nodes = vec![
        node(1, None, "WindowsTerminal.exe", false),
        node(2, Some(1), "pwsh.exe", false),
        node(3, Some(2), "claude.exe", false),
        node(4, None, "explorer.exe", false),
        node(5, Some(4), "codex.exe", false),
    ];
    mark_console_descendants(&mut nodes);
    assert!(nodes[2].has_tty);
    assert!(!nodes[4].has_tty, "launched from Explorer is not a terminal program");
    let programs = running_programs(&nodes);
    assert_eq!(programs.len(), 1);
    assert_eq!(programs[0].terminals, ["Windows Terminal"]);
}

#[test]
fn terminal_labels_per_os() {
    let mut vscode = node(1, None, "Code Helper", false);
    vscode.exe = Some(
        "/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper.app/Contents/MacOS/Code Helper".into(),
    );
    assert_eq!(terminal_label(&vscode).as_deref(), Some("VS Code"));
    assert_eq!(
        terminal_label(&node(2, None, "gnome-terminal-server", false)).as_deref(),
        Some("GNOME Terminal")
    );
    assert_eq!(terminal_label(&node(3, None, "cargo", false)), None);
}

#[test]
fn typed_names_are_validated_and_counted() {
    assert!(valid_name("claude"));
    assert!(!valid_name("/usr/bin/claude"));
    assert!(!valid_name("claude code"));
    assert!(!valid_name(""));
    assert_eq!(count_running(&mac_tree(), "Claude"), 3);
    assert_eq!(count_running(&mac_tree(), "gemini"), 1);
    assert_eq!(count_running(&mac_tree(), "nothing-here"), 0);
}

#[test]
fn suggestions_cover_the_three_groups() {
    let groups = suggestions();
    assert_eq!(
        groups.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
        [Category::AiAgent, Category::Build, Category::Transfer]
    );
    assert!(groups[0].1.iter().any(|t| t.key == "claude"));
    assert!(groups.iter().all(|(_, tools)| !tools.is_empty()));
}

#[test]
fn rewritten_titles_and_arguments_are_never_offered() {
    let mut token = node(2, Some(1), "session_token=abc123", true);
    token.exe = Some("/opt/tools/bin/helper".into());
    let user = node(3, Some(1), "someuser something", true);
    let mut titled = node(4, Some(1), "esbuild --service=0.25", true);
    titled.exe = Some("/repo/node_modules/@esbuild/darwin-arm64/bin/esbuild".into());
    let keys: Vec<String> = running_programs(&[node(1, None, "zsh", true), token, user, titled])
        .into_iter()
        .map(|p| p.key)
        .collect();
    assert_eq!(
        keys,
        ["esbuild", "helper"],
        "keys come from the executable file, never from process titles"
    );
    assert!(keys.iter().all(|k| !k.contains('=')));
}

#[test]
fn terminal_comes_from_environment_when_ancestry_is_hidden() {
    let mut claude = node(5, Some(999), "claude", true);
    claude.term_program = terminal_from_env(&[("TERM_PROGRAM".into(), "ghostty".into())]);
    let programs = running_programs(&[claude]);
    assert_eq!(programs[0].terminals, ["Ghostty"]);
    assert_eq!(
        terminal_from_env(&[("WT_SESSION".into(), "x".into())]).as_deref(),
        Some("Windows Terminal")
    );
    assert_eq!(
        terminal_from_env(&[("TERM_PROGRAM".into(), "tmux".into())]).as_deref(),
        Some("tmux")
    );
    assert_eq!(
        terminal_from_env(&[("HOME".into(), "/x".into())]),
        None,
        "negative control"
    );
}

#[test]
fn bare_words_after_an_interpreter_are_not_scripts() {
    assert_eq!(script_name("node", &args(&["node", "someuser"])), None);
    assert_eq!(
        script_name("node", &args(&["node", "session_token=abc"])),
        None
    );
    assert_eq!(
        script_name("node", &args(&["node", "/x/token=abc/run.js"])),
        None,
        "implausible stem"
    );
    assert_eq!(
        script_name("node", &args(&["node", "./server.mjs"])),
        Some("server".into())
    );
}
