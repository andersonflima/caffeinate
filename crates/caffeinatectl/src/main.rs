//! `caffeinatectl`: command-line control for the Caffeinate tray app.
//! Named so it never shadows Apple's `/usr/bin/caffeinate`.

use caffeinate_core::ipc;
use caffeinate_core::{Command, ConfigStore, ImportOptions, PauseOption, Response, StatusReport};
use std::process::ExitCode;
use time::{Duration, OffsetDateTime};

const USAGE: &str = "caffeinatectl — controla o app Caffeinate / controls the Caffeinate app

USO / USAGE:
  caffeinatectl status [--json]          situação atual / current status
  caffeinatectl pause [MIN|tomorrow]     pausa (padrão 30 min) / pause (default 30 min)
  caffeinatectl resume                   retoma / resume
  caffeinatectl on | off                 liga / desliga · enable / disable
  caffeinatectl import FILE [--display] [--ac-only] [--any-process] [--no-apps]
                                         importa nomes de processos, um por linha
  caffeinatectl simulate lid closed|open|auto
  caffeinatectl simulate power ac|battery|auto
                                         diagnóstico: substitui o sensor real
  caffeinatectl --version

Sem o app rodando, pause/resume/on/off editam o rules.json e valem quando ele abrir.
Without the app running, pause/resume/on/off edit rules.json and apply when it starts.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("caffeinatectl: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let json = words.contains(&"--json");
    let command = match words.as_slice() {
        [] | ["status", ..] => Command::Status,
        ["-h" | "--help" | "help", ..] => {
            println!("{USAGE}");
            return Ok(ExitCode::SUCCESS);
        }
        ["-V" | "--version", ..] => {
            println!("caffeinatectl {}", env!("CARGO_PKG_VERSION"));
            return Ok(ExitCode::SUCCESS);
        }
        ["pause"] => Command::Pause { minutes: 30 },
        ["pause", "tomorrow" | "amanha" | "amanhã"] => Command::PauseUntilTomorrow,
        ["pause", minutes] => minutes
            .parse()
            .ok()
            .and_then(Command::pause)
            .ok_or_else(|| format!("minutos inválidos / invalid minutes: {minutes}"))?,
        ["resume"] => Command::Resume,
        ["on"] => Command::Enable,
        ["off"] => Command::Disable,
        ["import", path, flags @ ..] => {
            let absolute = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
            Command::Import {
                path: absolute.to_string_lossy().into_owned(),
                options: ImportOptions {
                    prevent_display_sleep: flags.contains(&"--display"),
                    only_on_ac: flags.contains(&"--ac-only"),
                    require_terminal: !flags.contains(&"--any-process"),
                    resolve_apps: !flags.contains(&"--no-apps"),
                },
            }
        }
        ["simulate", "lid", value] => Command::SimulateLid {
            closed: tri(value, "closed", "open")?,
        },
        ["simulate", "power", value] => Command::SimulatePower {
            on_ac: tri(value, "ac", "battery")?,
        },
        _ => {
            return Err(format!(
                "comando desconhecido / unknown command: {}\n\n{USAGE}",
                words.join(" ")
            ))
        }
    };

    match ipc::request(&command) {
        Ok(response) => Ok(report(&response, json)),
        Err(e) if ipc::is_not_running(&e) => offline(command, json),
        Err(e) => Err(e.to_string()),
    }
}

fn tri(value: &str, yes: &str, no: &str) -> Result<Option<bool>, String> {
    match value {
        v if v == yes => Ok(Some(true)),
        v if v == no => Ok(Some(false)),
        "auto" => Ok(None),
        other => Err(format!("valor inválido / invalid value: {other}")),
    }
}

fn report(response: &Response, json: bool) -> ExitCode {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(response).unwrap_or_default()
        );
    } else {
        if !response.message.is_empty() {
            println!("{}", response.message);
        }
        if let Some(status) = &response.status {
            print_status(status);
        }
    }
    if response.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_status(s: &StatusReport) {
    println!("{}", s.summary);
    println!(
        "  enabled={} paused={} holding: system={} display={} lid_closed={} on_ac={}",
        s.enabled,
        s.paused,
        s.holding_system_sleep,
        s.holding_display_sleep,
        s.lid_closed,
        s.on_ac_power
    );
    if let Some(until) = s.paused_until {
        println!("  paused_until={until}");
    }
}

/// The app is not running: apply simple changes to rules.json directly.
fn offline(command: Command, json: bool) -> Result<ExitCode, String> {
    let store = ConfigStore::default_store();
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    let mut config = store.load_or_create().map_err(|e| e.to_string())?;
    match command {
        Command::Status => {
            eprintln!("caffeinatectl: o Caffeinate não está rodando / Caffeinate is not running");
            if let Ok(text) = std::fs::read_to_string(store.status_path()) {
                if json {
                    println!("{text}");
                } else if let Ok(status) = serde_json::from_str::<StatusReport>(&text) {
                    println!("(último estado / last known state)");
                    print_status(&status);
                }
            }
            return Ok(ExitCode::from(3));
        }
        Command::Pause { minutes } => {
            config.paused_until = Some(now + Duration::minutes(i64::from(minutes)))
        }
        Command::PauseUntilTomorrow => {
            config.paused_until = Some(PauseOption::UntilTomorrowMorning.end(now))
        }
        Command::Resume => config.paused_until = None,
        Command::Enable => config.enabled = true,
        Command::Disable => config.enabled = false,
        _ => return Err("o Caffeinate não está rodando / Caffeinate is not running".into()),
    }
    store.save(&config).map_err(|e| e.to_string())?;
    println!(
        "rules.json atualizado (app parado) / updated (app not running): {}",
        store.rules_path().display()
    );
    Ok(ExitCode::SUCCESS)
}
