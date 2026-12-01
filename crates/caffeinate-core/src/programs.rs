//! "Terminal program" rules for non-technical users: what is running inside
//! terminals right now, grouped under friendly names, plus one-click
//! suggestions. Pure functions over a process tree so every OS shares them.

use crate::rule::Rule;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Group shown in the suggestions list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    AiAgent,
    Build,
    Transfer,
    Other,
}

/// A well-known command-line program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownTool {
    /// Process name used by the rule (lower case, no `.exe`).
    pub key: &'static str,
    /// Name shown to people.
    pub name: &'static str,
    pub category: Category,
    /// Offered in "Suggestions" even when not running.
    pub suggested: bool,
}

const fn tool(key: &'static str, name: &'static str, category: Category, suggested: bool) -> KnownTool {
    KnownTool {
        key,
        name,
        category,
        suggested,
    }
}

/// Known programs. Order inside a category is the order of the suggestions.
pub const KNOWN_TOOLS: &[KnownTool] = &[
    tool("claude", "Claude Code", Category::AiAgent, true),
    tool("codex", "Codex", Category::AiAgent, true),
    tool("gemini", "Gemini CLI", Category::AiAgent, true),
    tool("devin", "Devin", Category::AiAgent, true),
    tool("aider", "Aider", Category::AiAgent, true),
    tool("cursor-agent", "Cursor Agent", Category::AiAgent, true),
    tool("opencode", "opencode", Category::AiAgent, false),
    tool("goose", "Goose", Category::AiAgent, false),
    tool("copilot", "GitHub Copilot CLI", Category::AiAgent, false),
    tool("ollama", "Ollama", Category::AiAgent, false),
    tool("cargo", "Cargo (Rust)", Category::Build, true),
    tool("npm", "npm", Category::Build, true),
    tool("pnpm", "pnpm", Category::Build, true),
    tool("yarn", "Yarn", Category::Build, true),
    tool("make", "make", Category::Build, true),
    tool("gradle", "Gradle", Category::Build, true),
    tool("xcodebuild", "Xcode build", Category::Build, true),
    tool("go", "Go", Category::Build, true),
    tool("docker", "Docker", Category::Build, true),
    tool("node", "Node.js", Category::Build, false),
    tool("bun", "Bun", Category::Build, false),
    tool("deno", "Deno", Category::Build, false),
    tool("npx", "npx", Category::Build, false),
    tool("rustc", "rustc", Category::Build, false),
    tool("cmake", "CMake", Category::Build, false),
    tool("ninja", "Ninja", Category::Build, false),
    tool("mvn", "Maven", Category::Build, false),
    tool("swift", "Swift", Category::Build, false),
    tool("dotnet", ".NET", Category::Build, false),
    tool("msbuild", "MSBuild", Category::Build, false),
    tool("python", "Python", Category::Build, false),
    tool("python3", "Python", Category::Build, false),
    tool("pip", "pip", Category::Build, false),
    tool("uv", "uv", Category::Build, false),
    tool("flutter", "Flutter", Category::Build, false),
    tool("podman", "Podman", Category::Build, false),
    tool("kubectl", "kubectl", Category::Build, false),
    tool("terraform", "Terraform", Category::Build, false),
    tool("ssh", "SSH", Category::Transfer, true),
    tool("rsync", "rsync", Category::Transfer, true),
    tool("curl", "curl", Category::Transfer, true),
    tool("wget", "wget", Category::Transfer, true),
    tool("git", "Git", Category::Transfer, true),
    tool("ffmpeg", "FFmpeg", Category::Transfer, true),
    tool("yt-dlp", "yt-dlp", Category::Transfer, true),
    tool("scp", "scp", Category::Transfer, false),
    tool("rclone", "rclone", Category::Transfer, false),
    tool("aria2c", "aria2", Category::Transfer, false),
];

/// Shells, multiplexers, pagers and other plumbing never offered as programs.
const NOISE: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "tcsh",
    "csh",
    "ksh",
    "nu",
    "xonsh",
    "elvish",
    "login",
    "tmux",
    "screen",
    "zellij",
    "sudo",
    "su",
    "doas",
    "env",
    "script",
    "ps",
    "top",
    "htop",
    "btop",
    "less",
    "more",
    "man",
    "sleep",
    "watch",
    "tail",
    "cat",
    "caffeinate",
    "caffeinatectl",
    "caffeinate-tray",
    "ssh-agent",
    "gpg-agent",
    "cmd",
    "powershell",
    "pwsh",
    "conhost",
    "openconsole",
    "windowsterminal",
    "vim",
    "nvim",
    "vi",
    "nano",
    "emacs",
    "starship",
    "gitstatusd",
    "gitstatusd-darwin-arm64",
];

/// Script names that stand for a well-known command (`node npm-cli.js` = `npm`).
const SCRIPT_ALIASES: &[(&str, &str)] = &[
    ("npm-cli", "npm"),
    ("npx-cli", "npx"),
    ("pnpm", "pnpm"),
    ("yarn", "yarn"),
    ("gradlew", "gradle"),
    ("gradle-wrapper", "gradle"),
];

/// Interpreters whose real program is their first script argument.
const INTERPRETERS: &[&str] = &["node", "bun", "deno", "python", "python3", "ruby", "perl"];

/// Lower-cased name without `.exe` and without a login-shell `-` prefix.
pub fn normalize(name: &str) -> String {
    let lower = name.trim().trim_start_matches('-').to_lowercase();
    lower.strip_suffix(".exe").map(str::to_owned).unwrap_or(lower)
}

fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// For interpreters (`node`, `python3`…), the program they run:
/// `node /usr/local/bin/gemini` -> `gemini`, `python3 -m pip install` -> `pip`.
pub fn script_name(name: &str, args: &[String]) -> Option<String> {
    if !INTERPRETERS.contains(&normalize(name).as_str()) {
        return None;
    }
    let mut rest = args.iter().skip(1);
    while let Some(arg) = rest.next() {
        if arg == "-m" {
            return rest.next().map(|module| normalize(module));
        }
        if arg.starts_with('-') {
            continue;
        }
        // Only a real script path counts; a bare word may be a rewritten title.
        let looks_like_script = !arg.contains(['=', ' '])
            && (arg.contains(['/', '\\'])
                || [".js", ".mjs", ".cjs", ".ts", ".py"]
                    .iter()
                    .any(|ext| arg.ends_with(ext)));
        if !looks_like_script {
            return None;
        }
        let base = basename(arg);
        let stem = [".js", ".mjs", ".cjs", ".ts", ".py"]
            .iter()
            .find_map(|ext| base.strip_suffix(ext))
            .unwrap_or(base);
        let stem = normalize(stem);
        if !plausible(&stem) {
            return None;
        }
        let aliased = SCRIPT_ALIASES
            .iter()
            .find(|(from, _)| *from == stem)
            .map(|(_, to)| (*to).to_owned());
        return Some(aliased.unwrap_or(stem));
    }
    None
}

/// The key a process is grouped and matched by: its script for interpreters, else its name.
pub fn program_key(name: &str, script: Option<&str>) -> String {
    script.map(normalize).unwrap_or_else(|| normalize(name))
}

pub fn known(key: &str) -> Option<&'static KnownTool> {
    let key = normalize(key);
    KNOWN_TOOLS.iter().find(|t| t.key == key)
}

/// "Claude Code" for `claude`; the key itself for unknown programs.
pub fn friendly_name(key: &str) -> String {
    known(key).map(|t| t.name.to_owned()).unwrap_or_else(|| normalize(key))
}

/// A process rule for a program key, named for people.
pub fn rule_for(key: &str) -> Rule {
    let key = normalize(key);
    let mut rule = Rule::process(&key);
    rule.name = friendly_name(&key);
    rule
}

/// One process in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessNode {
    pub pid: u32,
    pub parent: Option<u32>,
    pub name: String,
    pub exe: Option<String>,
    /// Program run by an interpreter (see [`script_name`]).
    pub script: Option<String>,
    /// Has a controlling terminal (macOS/Linux TTY; Windows: see [`mark_console_descendants`]).
    pub has_tty: bool,
    /// Terminal app from the environment (`TERM_PROGRAM`, `WT_SESSION`…), when known.
    pub term_program: Option<String>,
}

/// Terminal named by environment variables a terminal exports to its children.
pub fn terminal_from_env(vars: &[(String, String)]) -> Option<String> {
    let get = |key: &str| vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    if let Some(program) = get("TERM_PROGRAM") {
        let label = match program {
            "Apple_Terminal" => "Terminal",
            "iTerm.app" => "iTerm2",
            "ghostty" => "Ghostty",
            "WezTerm" => "WezTerm",
            "vscode" => "VS Code",
            "WarpTerminal" => "Warp",
            "Tabby" => "Tabby",
            "Hyper" => "Hyper",
            "rio" => "Rio",
            "tmux" => "tmux",
            "screen" => "screen",
            other => other,
        };
        return Some(label.to_owned());
    }
    [
        ("WT_SESSION", "Windows Terminal"),
        ("KITTY_WINDOW_ID", "kitty"),
        ("ALACRITTY_WINDOW_ID", "Alacritty"),
        ("WEZTERM_PANE", "WezTerm"),
        ("KONSOLE_VERSION", "Konsole"),
        ("PTYXIS_VERSION", "Ptyxis"),
        ("VTE_VERSION", "GNOME Terminal"),
    ]
    .iter()
    .find(|(key, _)| get(key).is_some())
    .map(|(_, label)| (*label).to_owned())
}

/// Executable name of a process: the file name of its executable when known
/// (process titles can be rewritten to arbitrary text), else its name.
pub fn executable_name(node: &ProcessNode) -> String {
    node.exe
        .as_deref()
        .map(|e| normalize(basename(e)))
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| normalize(&node.name))
}

/// Plausible program key: short, no spaces, paths or `=` (never an argument or a secret).
fn plausible(key: &str) -> bool {
    !key.is_empty() && key.len() <= 40 && !key.contains(|c: char| c.is_whitespace() || "=/\\:;".contains(c))
}

/// Terminal emulators and consoles, by executable name (Windows/Linux; macOS
/// uses the enclosing `.app`).
const TERMINAL_HOSTS: &[(&str, &str)] = &[
    ("windowsterminal", "Windows Terminal"),
    ("openconsole", "Windows Terminal"),
    ("conhost", "Console"),
    ("gnome-terminal-server", "GNOME Terminal"),
    ("kgx", "Console"),
    ("ptyxis", "Ptyxis"),
    ("ptyxis-agent", "Ptyxis"),
    ("konsole", "Konsole"),
    ("kitty", "kitty"),
    ("alacritty", "Alacritty"),
    ("wezterm-gui", "WezTerm"),
    ("ghostty", "Ghostty"),
    ("xterm", "xterm"),
    ("tilix", "Tilix"),
    ("terminator", "Terminator"),
    ("xfce4-terminal", "Xfce Terminal"),
    ("foot", "foot"),
    ("code", "VS Code"),
    ("sshd", "SSH"),
];

/// Outer `.app` bundle of a macOS executable path.
fn app_bundle(exe: &str) -> Option<&str> {
    exe.find(".app/").map(|i| &exe[..i + 4])
}

/// Label of a terminal host process, if `node` is one.
pub fn terminal_label(node: &ProcessNode) -> Option<String> {
    if let Some(bundle) = node.exe.as_deref().and_then(app_bundle) {
        let stem = basename(bundle).trim_end_matches(".app");
        return Some(if stem == "Visual Studio Code" {
            "VS Code".to_owned()
        } else {
            stem.to_owned()
        });
    }
    let name = normalize(&node.name);
    TERMINAL_HOSTS
        .iter()
        .find(|(host, _)| *host == name)
        .map(|(_, label)| (*label).to_owned())
}

fn ancestors<'a>(
    node: &'a ProcessNode,
    by_pid: &'a HashMap<u32, &'a ProcessNode>,
) -> impl Iterator<Item = &'a ProcessNode> {
    let mut seen = BTreeSet::new();
    let mut current = node.parent;
    std::iter::from_fn(move || {
        let pid = current?;
        if !seen.insert(pid) {
            return None;
        }
        let parent = *by_pid.get(&pid)?;
        current = parent.parent;
        Some(parent)
    })
}

/// Windows has no TTY: a process counts as "in a terminal" when a console
/// host or shell is among its ancestors.
pub fn mark_console_descendants(nodes: &mut [ProcessNode]) {
    const CONSOLE: &[&str] = &["windowsterminal", "openconsole", "conhost", "cmd", "powershell", "pwsh"];
    let flags: Vec<bool> = {
        let by_pid: HashMap<u32, &ProcessNode> = nodes.iter().map(|n| (n.pid, n)).collect();
        nodes
            .iter()
            .map(|n| ancestors(n, &by_pid).any(|a| CONSOLE.contains(&normalize(&a.name).as_str())))
            .collect()
    };
    for (node, flag) in nodes.iter_mut().zip(flags) {
        node.has_tty = flag;
    }
}

/// A program running in a terminal now, grouped by key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningProgram {
    pub key: String,
    pub name: String,
    pub category: Category,
    pub known: bool,
    pub processes: usize,
    /// Terminal apps it runs in ("Ghostty", "Windows Terminal"…).
    pub terminals: Vec<String>,
}

/// Programs running inside terminals: shells and plumbing removed, grouped by
/// program key, known tools first, then by name.
pub fn running_programs(nodes: &[ProcessNode]) -> Vec<RunningProgram> {
    let by_pid: HashMap<u32, &ProcessNode> = nodes.iter().map(|n| (n.pid, n)).collect();
    let mut groups: BTreeMap<String, (usize, BTreeSet<String>)> = BTreeMap::new();
    for node in nodes.iter().filter(|n| n.has_tty) {
        let key = node
            .script
            .as_deref()
            .map(normalize)
            .unwrap_or_else(|| executable_name(node));
        if !plausible(&key) || NOISE.contains(&key.as_str()) || terminal_label(node).is_some() {
            continue;
        }
        // A helper whose parent is the same program is part of it, not another entry.
        let parent_same = node
            .parent
            .and_then(|p| by_pid.get(&p))
            .is_some_and(|p| p.script.as_deref().map(normalize).unwrap_or_else(|| executable_name(p)) == key);
        let entry = groups.entry(key).or_default();
        if !parent_same {
            entry.0 += 1;
        }
        if let Some(label) = ancestors(node, &by_pid)
            .find_map(terminal_label)
            .or_else(|| node.term_program.clone())
        {
            entry.1.insert(label);
        }
    }
    let mut programs: Vec<RunningProgram> = groups
        .into_iter()
        .map(|(key, (count, terminals))| {
            let tool = known(&key);
            RunningProgram {
                name: friendly_name(&key),
                category: tool.map_or(Category::Other, |t| t.category),
                known: tool.is_some(),
                processes: count.max(1),
                terminals: terminals.into_iter().collect(),
                key,
            }
        })
        .collect();
    programs.sort_by(|a, b| {
        b.known
            .cmp(&a.known)
            .then(a.category.cmp(&b.category))
            .then(a.name.cmp(&b.name))
    });
    programs
}

/// How many processes match `key` now (for live feedback while typing).
pub fn count_running(nodes: &[ProcessNode], key: &str) -> usize {
    let wanted = normalize(key);
    if wanted.is_empty() {
        return 0;
    }
    nodes
        .iter()
        .filter(|n| {
            normalize(&n.name) == wanted
                || executable_name(n) == wanted
                || n.script.as_deref().is_some_and(|s| normalize(s) == wanted)
        })
        .count()
}

/// Suggestions grouped by category (only tools flagged `suggested`).
pub fn suggestions() -> Vec<(Category, Vec<&'static KnownTool>)> {
    [Category::AiAgent, Category::Build, Category::Transfer]
        .into_iter()
        .map(|category| {
            (
                category,
                KNOWN_TOOLS
                    .iter()
                    .filter(|t| t.suggested && t.category == category)
                    .collect(),
            )
        })
        .collect()
}

/// Validation for a typed program name: plain executable name, no path.
pub fn valid_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 64
        && !trimmed.contains(['/', '\\'])
        && !trimmed.contains(char::is_whitespace)
}
