# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/); versões seguem [SemVer](https://semver.org/lang/pt-BR/).

## [Não lançado / Unreleased]

### Segurança / Security
- O socket local entre `caffeinatectl` e o app (macOS/Linux) fica em um diretório **só do usuário** (0700, criado ou apertado se já existir e for seu; diretório de outro usuário ou link simbólico é recusado) e o arquivo do socket é 0600. Para caminhos longos o socket vai em `<temp>/caffeinate-<uid>/` (antes, direto no diretório temporário compartilhado). / The local socket between `caffeinatectl` and the app (macOS/Linux) now lives in a **user-only** directory (0700; created, or tightened when it exists and is yours; another user's directory or a symlink is refused) and the socket file is 0600. Long paths use `<temp>/caffeinate-<uid>/` (before, the shared temp dir itself). Windows (named pipe) fica para outro cartão. / Windows (named pipe) is left for another card.
- Diretório de dados que é um link simbólico **seu** (ex.: gerenciador de dotfiles) agora é resolvido e as checagens (dono, modo 0700) valem para o destino real; o diretório de fallback no temp compartilhado continua recusando links. A criação do diretório privado reconfere dono/tipo/modo depois de criar (corrida com outro processo). / A data directory that is **your own** symlink (e.g. a dotfiles manager) is now resolved and the checks (owner, mode 0700) apply to the real target; the shared-temp fallback directory still refuses symlinks. Creating the private directory re-checks owner/type/mode after creating it (race with another process).
- `caffeinate-install --quit` fecha só as cópias que estão abertas (no `--uninstall` com duas pastas, não a que não está aberta); o teste de "app aberto" compara caminhos canônicos (symlinks, `/var` vs `/private/var`). / `--quit` now quits only the copies that are open (with `--uninstall` over two folders, not the one that isn't); the "app is running" check compares canonical paths (symlinks, `/var` vs `/private/var`).
- `caffeinate-install`: o aviso de "app aberto" só vale para a cópia que está na pasta de destino (e `--quit` fecha exatamente essa cópia); testes cobrem os argumentos exatos de `codesign --verify --deep --strict` e `spctl --assess --type execute`. / The "app is running" check only counts the copy in the destination folder (and `--quit` quits exactly that copy); tests cover the exact `codesign --verify --deep --strict` and `spctl --assess --type execute` arguments.

## [1.0.1] - 2026-12-01

### Adicionado / Added
- Distribuição privada pelo npm (GitHub Packages): `@andersonflima/caffeinate` leva o app **notarizado** (Apple Silicon) e o comando `caffeinate-install` (instala/atualiza `Caffeinate.app` conferindo o SHA-256, a assinatura, o Team ID e o Gatekeeper antes da troca; recusa ou, com `--quit`, fecha o app em execução; `--uninstall` também remove o item de abrir ao iniciar; `--dir`). Veja README → Instalação privada. / Private npm distribution: `@andersonflima/caffeinate` ships the notarized app (Apple Silicon) and a `caffeinate-install` command (install/update with SHA-256 check; `--uninstall`; `--dir`).

### Alterado / Changed
- Novo fluxo **Programa do terminal** (substitui o botão "Processo…"): lista o que está rodando agora nos terminais com nomes amigáveis (Claude Code, Codex, Gemini CLI, Cargo, npm…), em qual terminal e quantos processos; sugestões com um clique (Agentes de IA, Builds e compilações, Downloads e servidores); "Digitar o nome do programa" recolhido, com validação e retorno ao vivo.
- Regras aparecem em linguagem simples ("Enquanto o Claude Code estiver rodando") com um ponto de status ao vivo.
- Programas rodados por interpretadores (ex.: `node …/gemini`, `python3 -m pip`) passam a ser reconhecidos pelo nome do programa.
- O ícone da barra de menus/bandeja abre um **painel** (em vez de um menu nativo) que **não fecha** ao marcar/desmarcar regras ou o "Ativado" — dá para alternar várias em sequência; fecha ao clicar fora, com Esc, em "Regras…", "Sair" ou numa pausa. No Linux o painel abre pelo item "Abrir Caffeinate" do menu da bandeja.
- Status por regra em texto: **Mantendo acordado agora** (com tooltip e rótulo acessível), **Aguardando abrir** ou **Rodando, mas sem segurar agora** (pausa, tampa fechada ou bateria); linha-resumo no topo ("Acordado por: …" / "Nada impedindo o repouso").
- Nova regra **Qualquer terminal**: vale para qualquer emulador de terminal conhecido (Terminal, iTerm2, Ghostty, Warp, kitty, Alacritty, WezTerm, Hyper, Tabby, Rio, Windows Terminal, PowerShell, Prompt de Comando, GNOME Terminal, Konsole, Ptyxis, Xfce Terminal, Tilix, Terminator, foot, xterm) e mostra qual está aberto ("Mantendo acordado: Ghostty"). Ao adicionar um app de terminal, o Caffeinate sugere essa regra.
- Ajuste **Idioma** (Sistema / Português / English); o padrão segue o idioma preferido do sistema.
- Regras sem `id` escritas à mão recebem um id estável na primeira leitura (antes, cada recarga gerava ids novos).
- `CAFFEINATE_DATA_DIR` permite usar outro diretório de dados (testes, capturas, uso portátil).
- Windows: "Só com terminal" passa a valer (processos abertos a partir do Windows Terminal, do console ou de um shell).

## [1.0.0] - 2026-12-01 (não publicada separadamente / not published separately)

### Adicionado / Added
- App de bandeja/barra de menus para macOS, Windows e Linux (Tauri v2).
- Regras por app (bundle id no macOS, caminho do executável em todos os SOs) e por processo de linha de comando (nome do executável, opção "só com terminal").
- Opções por regra: também a tela, só na tomada; opção global "nunca impedir com a tampa fechada" (ligada por padrão).
- Pausa por 30 min, 1 h ou até amanhã às 7h; liga/desliga geral.
- Janela de regras (pt-BR/inglês automático) com seletor de apps em execução/instalados, seletor de arquivo e processo por nome.
- `rules.json` editável à mão, recarregado em poucos segundos; `status.json` com o estado atual.
- `caffeinatectl` (pause/resume/on/off/status/import/simulate) via socket local; esquema `caffeinate://` (pause/resume/on/off).
- Abrir ao iniciar sessão, instância única, ícones template claro/escuro.
- CI em macOS, Windows e Ubuntu (testes do motor + testes de integração com as APIs reais) e release com instaladores não assinados.
