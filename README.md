<p align="center">
  <img src="assets/icons/app-icon.png" alt="" width="128" height="128">
</p>

<h1 align="center">Caffeinate</h1>

<p align="center">
  <strong>Mantém o computador acordado enquanto os apps e processos que você escolher estiverem abertos.</strong><br>
  macOS · Windows · Linux
</p>

<p align="center">
  <a href="https://github.com/andersonflima/caffeinate/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/andersonflima/caffeinate/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/andersonflima/caffeinate/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/andersonflima/caffeinate?sort=semver"></a>
  <a href="LICENSE"><img alt="Licença MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
  <img alt="Plataformas" src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-6b4226">
</p>

<p align="center"><a href="#português">Português</a> · <a href="#english">English</a></p>

<p align="center">
  <img src="docs/images/popover-light.png" alt="Painel do Caffeinate na barra de menus, tema claro: regras com o status Mantendo acordado agora ou Aguardando abrir" width="300">
  <img src="docs/images/popover-dark.png" alt="Painel do Caffeinate, tema escuro" width="300">
</p>
<p align="center">
  <img src="docs/images/rules-light.png" alt="Janela de regras, tema claro" width="420">
  <img src="docs/images/rules-dark.png" alt="Janela de regras, tema escuro" width="420">
</p>
<p align="center">
  <img src="docs/images/picker-light.png" alt="Escolha de Programa do terminal: o que roda agora nos terminais e sugestões" width="420">
</p>

> **Caffeinate não é o `caffeinate` da Apple.** É um app gráfico independente, multiplataforma, sem relação com a ferramenta de linha de comando `/usr/bin/caffeinate` do macOS — e não a chama. O executável se chama `caffeinate-tray` e a CLI, `caffeinatectl`, justamente para nunca sombrear a ferramenta do sistema.

---

## Português

### O que faz

Você define **regras**: "enquanto o Terminal estiver aberto", "enquanto o processo `claude` rodar num terminal", "enquanto o Xcode estiver aberto, mas só na tomada". Enquanto alguma regra ativa casar, o Caffeinate impede o **repouso por inatividade**; quando nenhuma casa, ele solta tudo na hora e o computador volta ao comportamento normal.

Por que não o `caffeinate -di` do terminal? Porque ele precisa ser lembrado, morto e religado à mão, não sabe de tampa fechada nem de bateria, e não existe no Windows/Linux.

### Recursos

- Ícone na barra de menus (macOS) / bandeja (Windows, Linux) com três estados: xícara com vapor (segurando), xícara vazia (nada segurando), xícara com pausa (pausado/desativado).
- Regras por **app** (escolha entre os apps abertos, os instalados ou pelo seletor de arquivo) e por **programa do terminal**: o Caffeinate mostra o que está rodando agora nos seus terminais (Claude Code, Codex, builds, downloads…) e você adiciona com um clique — sem precisar saber o nome do executável.
- Por regra: **também a tela** (impede o descanso de tela), **só na tomada**, e para programas do terminal **só com terminal** (ignora daemons com o mesmo nome).
- **Nunca impedir com a tampa fechada** (ligado por padrão): com a tampa fechada nada é segurado — dá para guardar o notebook na mochila.
- **Pausar** por 30 min, 1 h ou até amanhã às 7h; **Ativado** liga/desliga tudo.
- **Abrir ao iniciar sessão**, instância única, interface em português ou inglês conforme o sistema.
- `rules.json` legível e editável à mão (recarregado em poucos segundos).
- Automação: CLI `caffeinatectl` e links `caffeinate://`.
- Sem rede, sem telemetria.

### Como funciona

| | macOS | Windows | Linux |
|---|---|---|---|
| Manter acordado | Asserções IOKit `PreventUserIdleSystemSleep` / `PreventUserIdleDisplaySleep` | `SetThreadExecutionState(ES_SYSTEM_REQUIRED \| ES_DISPLAY_REQUIRED)` | Inibidor do logind (`idle`) e `org.freedesktop.ScreenSaver.Inhibit` (tela) |
| Tampa fechada | IOKit `AppleClamshellState` | notificação `GUID_LIDSWITCH_STATE_CHANGE` | propriedade `LidClosed` do logind |
| Na tomada | IOPS (fonte de energia ativa) | `GetSystemPowerStatus` | `/sys/class/power_supply` (`Mains`) |
| Apps/programas | lista de processos + bundle id + TTY | lista de processos (caminho do `.exe`) + console/shell de origem | lista de processos + `/proc/<pid>/stat` (TTY) |

O estado é reavaliado a cada 2 s (a lista de processos, no máximo a cada 4 s). Nenhum processo filho é criado: as asserções pertencem ao próprio app, então se ele fechar ou cair, o sistema as solta.

Ordem de decisão: **desativado** → **pausado** → **tampa fechada** → regras (as "só na tomada" esperam a tomada).

### Instalação

Baixe em [Releases](https://github.com/andersonflima/caffeinate/releases/latest). Os instaladores **não são assinados** (projeto gratuito, sem certificado pago), então o sistema pede uma confirmação na primeira vez.

| SO | Arquivo | Primeira execução |
|---|---|---|
| macOS 11+ (Apple Silicon e Intel) | `Caffeinate_x.y.z_universal.dmg` | Arraste para Aplicativos. Ao abrir, o macOS avisa que não pode verificar o desenvolvedor: abra **Ajustes do Sistema → Privacidade e Segurança** e clique em **Abrir Mesmo Assim** (ou clique com o botão direito no app → **Abrir**). |
| Windows 10/11 | `Caffeinate_x.y.z_x64-setup.exe` ou `Caffeinate_x.y.z_x64_en-US.msi` | No aviso do SmartScreen, clique em **Mais informações → Executar assim mesmo**. |
| Linux (x86_64) | `caffeinate_x.y.z_amd64.AppImage` ou `caffeinate_x.y.z_amd64.deb` | AppImage: `chmod +x caffeinate_*.AppImage && ./caffeinate_*.AppImage`. Deb: `sudo apt install ./caffeinate_*.deb`. Precisa de um painel com suporte a ícones de bandeja (AppIndicator); no GNOME, instale a extensão *AppIndicator and KStatusNotifierItem Support*. |

A CLI `caffeinatectl` vem separada em cada release (`caffeinatectl-<so>.tar.gz`/`.zip`): extraia e coloque num diretório do `PATH` (ex.: `~/.local/bin`).

#### Compilar do código-fonte

Pré-requisitos em [CONTRIBUTING.md](CONTRIBUTING.md#ambiente--setup).

```bash
git clone https://github.com/andersonflima/caffeinate.git && cd caffeinate
npm ci
npx tauri build                          # instaladores em target/release/bundle/
cargo install --path crates/caffeinatectl   # a CLI
```

### Uso

#### Painel da barra de menus

Clique no ícone para abrir o painel (no Linux: item **Abrir Caffeinate** do menu da bandeja). Marcar e desmarcar regras ou o **Ativado** não fecha o painel — dá para alternar várias seguidas; ele fecha ao clicar fora, com **Esc**, em **Regras…**, **Sair** ou numa pausa. Setas ↑/↓ navegam pelos controles.

| Item | O que faz |
|---|---|
| *linha de status* | O que está segurando agora ("Acordado por: Terminal, claude"), ou por que nada está ("Tampa fechada", "Na bateria…", "Pausado até 14:30"). |
| **Ativado** | Liga/desliga tudo. Desligado, nada é segurado. |
| **Retomar agora** | Aparece só durante uma pausa. |
| **Pausar por 30 min / 1 h / até amanhã (7h)** | Solta tudo até o horário; depois volta sozinho. |
| **Regras** | Liga/desliga cada regra. Cada uma mostra seu estado: **Mantendo acordado agora** (está impedindo o repouso), **Aguardando abrir** (ativa, mas o app/programa não está rodando) ou **Rodando, mas sem segurar agora** (pausa, tampa fechada ou bateria). Passe o mouse para a explicação. |
| **Regras…** | Abre a janela de regras. |
| **Abrir ao iniciar sessão** | Inicia o app no login. |
| **Sair** | Solta todas as asserções e fecha o app. **Sobre o Caffeinate** fica no menu do botão direito. |

#### Regras e ajustes

Na janela **Regras…**:

- **App em execução** — lista os apps abertos (e os instalados), com busca.
- **Escolher app…** — seletor de arquivo (`.app` no macOS, `.exe`/atalho do Menu Iniciar no Windows, executável no Linux).
- **Programa do terminal** — mantém o computador acordado enquanto um programa roda no terminal, como o Claude Code ou um build:
  - **Rodando agora nos terminais**: o que está aberto nos seus terminais, com nome amigável, em qual terminal e quantos processos. Clique em **Adicionar**.
  - **Sugestões**: Agentes de IA (Claude Code, Codex, Gemini CLI, Devin, Aider, Cursor Agent), Builds e compilações (Cargo, npm, pnpm, Yarn, make, Gradle, Xcode build, Go, Docker) e Downloads e servidores (SSH, rsync, curl, wget, Git, FFmpeg, yt-dlp) — dá para adicionar mesmo que não estejam rodando agora. Um ponto verde indica que já estão rodando.
  - **Digitar o nome do programa** (recolhido, para casos avançados): valida o nome e mostra ao vivo "Rodando agora: 2" ou "Não encontrado agora — a regra vale quando ele abrir".

Cada regra aparece em linguagem simples — "Enquanto o Claude Code estiver rodando" — com um ponto verde quando está ativa agora.

Opções de cada regra:

| Opção | Efeito |
|---|---|
| interruptor | Regra ativa ou não. |
| **Também a tela** | Além do sistema, impede que a tela apague. |
| **Só na tomada** | Na bateria a regra fica em espera. |
| **Só com terminal** (programas do terminal) | Só conta processos abertos num terminal — ignora daemons em segundo plano com o mesmo nome. No Windows vale para o que foi aberto no Windows Terminal, no console ou num shell. |

- **Qualquer terminal** — vale para qualquer emulador de terminal conhecido (Terminal, iTerm2, Ghostty, Warp, kitty, Alacritty, WezTerm, Hyper, Tabby, Rio; Windows Terminal, PowerShell, Prompt de Comando; GNOME Terminal, Konsole, Ptyxis, Xfce Terminal, Tilix, Terminator, foot, xterm) e mostra qual está aberto: "Mantendo acordado: Ghostty". Fica nas sugestões de **Programa do terminal** e é sugerida quando você adiciona um app de terminal específico (uma regra de app "Terminal" vale só para o Terminal da Apple).

Ajustes gerais: **Ativado**, **Nunca impedir com a tampa fechada**, **Abrir ao iniciar sessão** e **Idioma** (Sistema, Português, English — "Sistema" segue o idioma preferido do macOS/Windows/Linux).

#### `caffeinatectl`

```bash
caffeinatectl status            # situação atual (use --json para máquina)
caffeinatectl pause 120         # pausa por 120 min
caffeinatectl pause tomorrow    # até amanhã às 7h
caffeinatectl resume
caffeinatectl off               # desativa / on reativa
caffeinatectl import lista.txt  # importa nomes de processos (um por linha, # comenta)
caffeinatectl simulate lid closed   # diagnóstico: finge tampa fechada (auto volta ao sensor)
```

Fala com o app por um socket local (arquivo no diretório de configuração no macOS/Linux, *named pipe* no Windows). Com o app fechado, `pause`/`resume`/`on`/`off` editam o `rules.json` e valem quando ele abrir. Código de saída 3 = app não está rodando.

#### Links `caffeinate://`

```text
caffeinate://pause?minutes=45
caffeinate://pause?until=tomorrow
caffeinate://resume
caffeinate://on        caffeinate://off
```

```bash
open -g "caffeinate://pause?minutes=45"        # macOS
start "" "caffeinate://resume"                  # Windows (cmd)
xdg-open "caffeinate://pause?minutes=45"        # Linux
```

Por segurança, links só aceitam pausar, retomar, ligar e desligar (qualquer página web pode abrir um link).

#### Receitas de automação

Pausar antes de um deslocamento e retomar depois:

```bash
# cron (macOS/Linux): seg e ter às 04:20 pausa por 2 h
20 4 * * 1,2  caffeinatectl pause 120
```

macOS com `launchd` (`~/Library/LaunchAgents/local.caffeinate.pause.plist`):

```xml
<plist version="1.0"><dict>
  <key>Label</key><string>local.caffeinate.pause</string>
  <key>ProgramArguments</key><array><string>/usr/local/bin/caffeinatectl</string><string>pause</string><string>120</string></array>
  <key>StartCalendarInterval</key><array>
    <dict><key>Weekday</key><integer>1</integer><key>Hour</key><integer>4</integer><key>Minute</key><integer>20</integer></dict>
    <dict><key>Weekday</key><integer>2</integer><key>Hour</key><integer>4</integer><key>Minute</key><integer>20</integer></dict>
  </array>
</dict></plist>
```

Windows (Agendador de Tarefas):

```powershell
schtasks /Create /TN "Caffeinate pausa" /SC WEEKLY /D MON,TUE /ST 04:20 /TR "caffeinatectl.exe pause 120"
```

Em scripts que dormem o Mac de propósito (`pmset sleepnow`), rode `caffeinatectl pause N` antes e `caffeinatectl resume` ao voltar.

### Arquivo de configuração

| SO | Local |
|---|---|
| macOS | `~/Library/Application Support/Caffeinate/rules.json` |
| Windows | `%APPDATA%\Caffeinate\rules.json` |
| Linux | `$XDG_CONFIG_HOME/Caffeinate/rules.json` (normalmente `~/.config/Caffeinate/rules.json`) |

Ao lado fica o `status.json` (último estado, escrito pelo app). A variável de ambiente `CAFFEINATE_DATA_DIR` troca esse diretório (testes, uso portátil). Exemplo comentado (o JSON real não aceita comentários; veja [`examples/rules.example.json`](examples/rules.example.json)):

```jsonc
{
  "enabled": true,                // Ativado
  "neverWithLidClosed": true,     // Nunca impedir com a tampa fechada
  "pausedUntil": "2026-12-01T14:30:00-03:00",  // opcional: pausa em andamento
  "language": "pt",               // opcional: "pt" ou "en"; ausente = idioma do sistema
  "rules": [
    { "kind": "app", "name": "Terminal", "bundleID": "com.apple.Terminal",
      "preventDisplaySleep": true },                       // também a tela
    { "kind": "app", "name": "Code", "appPath": "C:\\Program Files\\Microsoft VS Code\\Code.exe" },
    { "kind": "process", "processName": "claude" },        // só com terminal (padrão)
    { "kind": "process", "processName": "ffmpeg", "requireTerminal": false, "onlyOnAC": true },
    { "kind": "anyTerminal" }                               // Qualquer terminal
  ]
}
```

Programas rodados por interpretadores (`node …/gemini`, `python3 -m pip`) casam pelo nome do programa (`gemini`, `pip`). Só `kind` é obrigatório; o resto tem padrão (`enabled: true`, `requireTerminal: true`, demais `false`). Regras de app casam pelo `bundleID` (macOS) ou pelo `appPath` (o executável, ou qualquer processo dentro do `.app`).

### Perguntas frequentes

- **Fechei a tampa e o Mac dormiu mesmo com uma regra ativa.** É o esperado: com "Nunca impedir com a tampa fechada" o app solta tudo; e, no macOS, nenhuma asserção de inatividade impede o repouso ao fechar a tampa sem monitor externo.
- **Sistema × tela.** Por padrão só o repouso do sistema é impedido — a tela pode apagar e o bloqueio de tela continua valendo. Marque **Também a tela** para manter a tela acesa.
- **Como confiro?** macOS: `pmset -g assertions | grep Caffeinate`. Windows (admin): `powercfg /requests`. Linux: `systemd-inhibit --list`.
- **Políticas corporativas.** Políticas de energia/MDM da empresa podem forçar o repouso ou o bloqueio por cima de qualquer app; o Caffeinate não tenta contorná-las.
- **Linux sem ícone.** O painel precisa de suporte a AppIndicator/StatusNotifierItem.
- **Privacidade.** Nenhum acesso à rede, nenhuma telemetria. O app só lê a lista de processos local e escreve no próprio diretório de configuração.

### Desinstalar

| SO | Passos |
|---|---|
| macOS | Desmarque **Abrir ao iniciar sessão**, saia e mova `Caffeinate.app` para o Lixo; apague `~/Library/Application Support/Caffeinate`. |
| Windows | **Configurações → Aplicativos → Caffeinate → Desinstalar**; apague `%APPDATA%\Caffeinate`. |
| Linux | `sudo apt remove caffeinate` (deb) ou apague o AppImage; apague `~/.config/Caffeinate` e, se usou "Abrir ao iniciar sessão", `~/.config/autostart/Caffeinate.desktop`. |

### Desenvolvimento

```text
crates/caffeinate-core/      motor de regras, config, protocolo, i18n, Controller (sem dependências de SO)
crates/caffeinate-platform/  backends por SO: keepawake, tampa, tomada, processos, lista de apps
crates/caffeinatectl/        a CLI
src-tauri/                   o app (bandeja, janela, socket, links, iniciar sessão)
ui/                          a janela de regras (HTML/CSS/JS sem build)
assets/icons/                SVGs de origem dos ícones (scripts/render-icons.sh gera os PNG/ICNS/ICO)
```

```bash
cargo test -p caffeinate-core -p caffeinatectl
cargo test -p caffeinate-platform -- --test-threads=1   # usa as APIs reais do SO
npm run tauri dev
```

**Release:** atualize a versão em `Cargo.toml` (workspace) e `package.json`, registre no `CHANGELOG.md`, faça o merge em `main` e crie a tag `vX.Y.Z`. O workflow *Release* gera `.dmg` universal, `.msi`/`.exe`, `.AppImage`/`.deb` e a `caffeinatectl` de cada SO.

Contribuições: veja [CONTRIBUTING.md](CONTRIBUTING.md). Licença: [MIT](LICENSE).

---

## Instalação privada pelo npm / Private install via npm

Para quem recebe o app pelo registro privado do GitHub Packages (Apple Silicon, **notarizado**). Precisa de um token clássico com `read:packages`.
For people who get the app from the private GitHub Packages registry (Apple Silicon, **notarized**). Needs a classic token with `read:packages`.

```sh
npm config set @andersonflima:registry https://npm.pkg.github.com
npm config set //npm.pkg.github.com/:_authToken "$GITHUB_PACKAGES_TOKEN"
npm i -g @andersonflima/caffeinate
caffeinate-install             # instala ou atualiza Caffeinate.app (/Applications ou ~/Applications) / install or update
caffeinate-install --quit      # se o app estiver aberto, pede para fechar antes da troca (sem --quit, recusa) / asks a running app to quit first (without --quit it refuses)
caffeinate-install --uninstall # remove o app e o item de abrir ao iniciar; as regras e os dados ficam / removes the app and its start-at-login item; rules and data stay
```

O comando confere o SHA-256 do DMG contra o `manifest.json` antes de montar e, antes de trocar o app antigo, confere a assinatura (`codesign`), o Team ID do dono e a aceitação do Gatekeeper (`spctl`); se algo não conferir, nada é instalado e o app antigo fica. `--dir <pasta>` instala só naquela pasta. / The command checks the DMG's SHA-256 against `manifest.json` before mounting and, before replacing the old app, checks the signature (`codesign`), the owner's Team ID and Gatekeeper acceptance (`spctl`); if anything fails, nothing is installed and the old app stays. `--dir <folder>` installs only there.

**Publicar uma versão (mantenedor) / Publishing a version (maintainer)** — [docs/RELEASE.md](docs/RELEASE.md).

## English

### What it does

You define **rules** — "while Terminal is open", "while a `claude` process runs in a terminal", "while Xcode is open, but only on AC power". While any enabled rule matches, Caffeinate prevents **idle sleep**; when none does, it releases everything immediately and the computer behaves normally again.

**Not Apple's `caffeinate`:** this is an independent, cross-platform GUI app, unrelated to macOS's `/usr/bin/caffeinate` command-line tool, which it never calls. Its executable is `caffeinate-tray` and its CLI is `caffeinatectl`, so neither shadows the system tool.

### Features

- Menu-bar (macOS) / tray (Windows, Linux) icon with three states: steaming cup (holding), plain cup (idle), cup with pause bars (paused/disabled); template/light/dark variants.
- **App** rules (pick from running apps, installed apps or a file picker) and **terminal program** rules: Caffeinate lists what is running in your terminals right now (Claude Code, Codex, builds, downloads…) and you add it with one click — no executable names needed.
- Per rule: **Display too**, **AC power only**, and for terminal programs **Terminal only** (ignores background daemons with the same name).
- **Never hold with the lid closed** (on by default).
- **Pause** for 30 min, 1 h or until tomorrow 7 AM; **Enabled** master switch.
- **Open at login**, single instance, Portuguese or English UI from the system locale.
- Human-editable `rules.json`, reloaded within seconds.
- Automation through the `caffeinatectl` CLI and `caffeinate://` links.
- No network access, no telemetry.

### How it works

| | macOS | Windows | Linux |
|---|---|---|---|
| Keep awake | IOKit assertions `PreventUserIdleSystemSleep` / `PreventUserIdleDisplaySleep` | `SetThreadExecutionState(ES_SYSTEM_REQUIRED \| ES_DISPLAY_REQUIRED)` | logind `idle` inhibitor and `org.freedesktop.ScreenSaver.Inhibit` (display) |
| Lid closed | IOKit `AppleClamshellState` | `GUID_LIDSWITCH_STATE_CHANGE` notification | logind `LidClosed` property |
| On AC | IOPS providing power source | `GetSystemPowerStatus` | `/sys/class/power_supply` (`Mains`) |
| Apps/programs | process table + bundle id + TTY | process table (`.exe` path) + originating console/shell | process table + `/proc/<pid>/stat` (TTY) |

State is re-evaluated every 2 s (process table at most every 4 s). No child processes: the assertions belong to the app itself, so the OS drops them if it quits or crashes. Decision order: **disabled** → **paused** → **lid closed** → rules (AC-only rules wait for AC).

### Install

Download from [Releases](https://github.com/andersonflima/caffeinate/releases/latest). Builds are **unsigned** (free project, no paid certificate):

| OS | File | First run |
|---|---|---|
| macOS 11+ (Apple Silicon & Intel) | `Caffeinate_x.y.z_universal.dmg` | Drag to Applications. When macOS says it can't verify the developer, open **System Settings → Privacy & Security** and click **Open Anyway** (or right-click the app → **Open**). |
| Windows 10/11 | `Caffeinate_x.y.z_x64-setup.exe` or `Caffeinate_x.y.z_x64_en-US.msi` | On the SmartScreen prompt click **More info → Run anyway**. |
| Linux (x86_64) | `caffeinate_x.y.z_amd64.AppImage` or `caffeinate_x.y.z_amd64.deb` | AppImage: `chmod +x caffeinate_*.AppImage && ./caffeinate_*.AppImage`. Deb: `sudo apt install ./caffeinate_*.deb`. Needs a panel with tray (AppIndicator) support; on GNOME install the *AppIndicator and KStatusNotifierItem Support* extension. |

`caffeinatectl` ships separately per OS in each release (`caffeinatectl-<os>.tar.gz`/`.zip`); put it on your `PATH`.

Build from source: see [CONTRIBUTING.md](CONTRIBUTING.md), then `npm ci && npx tauri build` and `cargo install --path crates/caffeinatectl`.

### Usage

- **Panel:** click the icon (Linux: tray menu → **Open Caffeinate**). Toggling rules or **Enabled** keeps it open so you can change several in a row; it closes on outside click, **Esc**, **Rules…**, **Quit** or a pause. Shows a summary line, **Enabled**, pauses, each rule with its status — **Keeping awake now**, **Waiting**, or **Running, but not holding now** (paused, lid closed, on battery) — **Open at login** and **Quit**. **About** is in the right-click menu.
- **Any terminal** rule: matches any known terminal emulator on each OS and names the one running ("Keeping awake: Ghostty"); suggested when you add a specific terminal app.
- **Language**: System / Português / English in the rules window.
- **Rules window:** **Running app** (searchable list of running and installed apps), **Choose app…** (file picker), **Terminal program** — programs running in your terminals now with friendly names, the terminal they run in and the process count; one-click **Suggestions** (AI agents, Builds and compiles, Downloads and servers); and a collapsed **Type the program name** with validation and live feedback. Rules read as "While Claude Code is running" with a live status dot. Per-rule switch plus **Display too**, **AC power only**, **Terminal only**. General: **Enabled**, **Never hold with the lid closed**, **Open at login**.
- **CLI:** `caffeinatectl status [--json] | pause [MIN|tomorrow] | resume | on | off | import FILE | simulate lid|power …`. Talks to the app over a local socket (named pipe on Windows); with the app closed, `pause/resume/on/off` edit `rules.json`. Exit code 3 = app not running.
- **URL scheme:** `caffeinate://pause?minutes=45`, `caffeinate://pause?until=tomorrow`, `caffeinate://resume`, `caffeinate://on`, `caffeinate://off` (only these, since any web page can open a link).
- **Automation recipes:** see the cron, launchd and Task Scheduler examples in the Portuguese section above — the commands are the same.

### Configuration file

macOS `~/Library/Application Support/Caffeinate/rules.json` · Windows `%APPDATA%\Caffeinate\rules.json` · Linux `$XDG_CONFIG_HOME/Caffeinate/rules.json`. See the annotated example above and [`examples/rules.example.json`](examples/rules.example.json). Only `kind` is required per rule; defaults are `enabled: true`, `requireTerminal: true`, everything else `false`.

### FAQ

- **The Mac slept with the lid closed although a rule matched** — by design ("Never hold with the lid closed"), and on macOS idle assertions never prevent clamshell sleep without an external display anyway.
- **System vs display sleep** — by default only system idle sleep is prevented; the screen may still turn off and lock. Enable **Display too** to keep it on.
- **Verify it** — macOS `pmset -g assertions | grep Caffeinate`, Windows (admin) `powercfg /requests`, Linux `systemd-inhibit --list`.
- **Corporate policies** — MDM/power policies can force sleep or lock over any app; Caffeinate does not try to bypass them.
- **Privacy** — no network access, no telemetry.

### Uninstall

macOS: turn off **Open at login**, quit, move `Caffeinate.app` to the Trash and delete `~/Library/Application Support/Caffeinate`. Windows: **Settings → Apps → Caffeinate → Uninstall**, delete `%APPDATA%\Caffeinate`. Linux: `sudo apt remove caffeinate` or delete the AppImage; delete `~/.config/Caffeinate` and `~/.config/autostart/Caffeinate.desktop`.

### Development

Project layout, tests and release steps are in the Portuguese section above and in [CONTRIBUTING.md](CONTRIBUTING.md). License: [MIT](LICENSE).
