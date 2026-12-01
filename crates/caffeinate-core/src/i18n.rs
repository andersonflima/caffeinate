use serde::Serialize;

/// UI language, chosen from the system locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Lang {
    Pt,
    En,
}

impl Lang {
    /// Portuguese for any `pt*` locale, English otherwise.
    pub fn from_locale(locale: Option<&str>) -> Self {
        match locale {
            Some(l) if l.to_lowercase().starts_with("pt") => Lang::Pt,
            _ => Lang::En,
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::Pt => &PT,
            Lang::En => &EN,
        }
    }
}

/// Every user-facing string. Serialized as-is to the settings window.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Strings {
    pub lang: &'static str,
    // Status lines
    pub status_disabled: &'static str,
    pub status_paused_until: &'static str,
    pub status_lid_closed: &'static str,
    pub status_on_battery: &'static str,
    pub status_idle: &'static str,
    pub status_holding: &'static str,
    // Menu
    pub enabled: &'static str,
    pub pause_30: &'static str,
    pub pause_60: &'static str,
    pub pause_tomorrow: &'static str,
    pub resume_now: &'static str,
    pub rules: &'static str,
    pub no_rules: &'static str,
    pub rules_window: &'static str,
    pub launch_at_login: &'static str,
    pub about: &'static str,
    pub quit: &'static str,
    // Settings window
    pub window_title: &'static str,
    pub general: &'static str,
    pub never_lid_closed: &'static str,
    pub never_lid_closed_help: &'static str,
    pub situation: &'static str,
    pub add_running_app: &'static str,
    pub choose_app: &'static str,
    pub add_process: &'static str,
    pub process_placeholder: &'static str,
    pub add: &'static str,
    pub cancel: &'static str,
    pub remove: &'static str,
    pub kind_app: &'static str,
    pub kind_process: &'static str,
    pub opt_display: &'static str,
    pub opt_ac_only: &'static str,
    pub opt_terminal: &'static str,
    pub opt_terminal_help: &'static str,
    pub rules_help: &'static str,
    pub empty_rules: &'static str,
    pub config_file: &'static str,
    pub reveal_config: &'static str,
    pub config_help: &'static str,
    pub search_apps: &'static str,
    pub no_apps_found: &'static str,
    // CLI
    pub app_not_running: &'static str,
}

pub static PT: Strings = Strings {
    lang: "pt-BR",
    status_disabled: "Desativado",
    status_paused_until: "Pausado até {time}",
    status_lid_closed: "Tampa fechada: nada impedindo",
    status_on_battery: "Na bateria: {names} só segura na tomada",
    status_idle: "Nada impedindo o computador de dormir",
    status_holding: "Acordado por: {names}",
    enabled: "Ativado",
    pause_30: "Pausar por 30 min",
    pause_60: "Pausar por 1 h",
    pause_tomorrow: "Pausar até amanhã (7h)",
    resume_now: "Retomar agora",
    rules: "Regras",
    no_rules: "Nenhuma regra",
    rules_window: "Regras…",
    launch_at_login: "Abrir ao iniciar sessão",
    about: "Sobre o Caffeinate",
    quit: "Sair do Caffeinate",
    window_title: "Regras do Caffeinate",
    general: "Geral",
    never_lid_closed: "Nunca impedir com a tampa fechada",
    never_lid_closed_help:
        "Solta tudo enquanto a tampa do notebook estiver fechada (ex.: na mochila).",
    situation: "Situação",
    add_running_app: "App em execução",
    choose_app: "Escolher app…",
    add_process: "Processo…",
    process_placeholder: "nome do executável (ex.: claude)",
    add: "Adicionar",
    cancel: "Cancelar",
    remove: "Remover",
    kind_app: "App",
    kind_process: "Processo de linha de comando",
    opt_display: "Também a tela",
    opt_ac_only: "Só na tomada",
    opt_terminal: "Só com terminal",
    opt_terminal_help: "Ignora processos em segundo plano (daemons) com o mesmo nome.",
    rules_help:
        "Enquanto uma regra ativa casar, o computador não entra em repouso por inatividade.",
    empty_rules: "Nenhuma regra ainda. Adicione um app ou um processo.",
    config_file: "Arquivo de regras",
    reveal_config: "Mostrar arquivo",
    config_help: "O rules.json pode ser editado à mão; as mudanças valem em poucos segundos.",
    search_apps: "Buscar app…",
    no_apps_found: "Nenhum app encontrado",
    app_not_running: "o Caffeinate não está rodando",
};

pub static EN: Strings = Strings {
    lang: "en",
    status_disabled: "Disabled",
    status_paused_until: "Paused until {time}",
    status_lid_closed: "Lid closed: nothing held",
    status_on_battery: "On battery: {names} only hold on AC power",
    status_idle: "Nothing is keeping the computer awake",
    status_holding: "Kept awake by: {names}",
    enabled: "Enabled",
    pause_30: "Pause for 30 min",
    pause_60: "Pause for 1 h",
    pause_tomorrow: "Pause until tomorrow (7 AM)",
    resume_now: "Resume now",
    rules: "Rules",
    no_rules: "No rules",
    rules_window: "Rules…",
    launch_at_login: "Open at login",
    about: "About Caffeinate",
    quit: "Quit Caffeinate",
    window_title: "Caffeinate Rules",
    general: "General",
    never_lid_closed: "Never hold with the lid closed",
    never_lid_closed_help: "Releases everything while the laptop lid is closed (e.g. in a bag).",
    situation: "Status",
    add_running_app: "Running app",
    choose_app: "Choose app…",
    add_process: "Process…",
    process_placeholder: "executable name (e.g. claude)",
    add: "Add",
    cancel: "Cancel",
    remove: "Remove",
    kind_app: "App",
    kind_process: "Command-line process",
    opt_display: "Display too",
    opt_ac_only: "AC power only",
    opt_terminal: "Terminal only",
    opt_terminal_help: "Ignores background processes (daemons) with the same name.",
    rules_help: "While an enabled rule matches, the computer does not idle-sleep.",
    empty_rules: "No rules yet. Add an app or a process.",
    config_file: "Rules file",
    reveal_config: "Show file",
    config_help: "rules.json can be edited by hand; changes apply within seconds.",
    search_apps: "Search apps…",
    no_apps_found: "No apps found",
    app_not_running: "Caffeinate is not running",
};
