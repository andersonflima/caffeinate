# Contribuindo / Contributing

Obrigado pelo interesse! / Thanks for your interest!

## Ambiente / Setup

| SO / OS | Pré-requisitos / Prerequisites |
|---|---|
| macOS | Xcode Command Line Tools, Rust stable (`rustup`), Node 20+ |
| Windows | Visual Studio Build Tools (C++), WebView2 (já vem no Windows 11), Rust stable, Node 20+ |
| Linux (Debian/Ubuntu) | `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf`, Rust stable, Node 20+ |

```bash
npm ci
cargo test -p caffeinate-core -p caffeinatectl          # motor, controller, CLI
cargo test -p caffeinate-platform -- --test-threads=1   # APIs reais do SO / real OS APIs
npm run tauri dev                                        # app em modo dev
```

Ícones: edite os SVGs em `assets/icons/` e rode `scripts/render-icons.sh` (precisa de `rsvg-convert`) e depois `npx tauri icon assets/icons/app-icon.png -o src-tauri/icons`.

## Regras / Rules

- `cargo fmt --all` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Lógica nova no motor vem com teste em `crates/caffeinate-core/tests` (inclua um controle negativo: o teste precisa falhar se a regra quebrar).
- Código específico de SO fica em `crates/caffeinate-platform` atrás dos traits `KeepAwake`/`Sensors`.
- Textos de interface ficam em `crates/caffeinate-core/src/i18n.rs` nas duas línguas.
- Sem telemetria e sem acesso à rede.

## Fluxo / Workflow

`feature/*` → PR para `develop` → PR de release para `main` → tag `vX.Y.Z` (dispara o workflow de release). Atualize o `CHANGELOG.md` no PR.
