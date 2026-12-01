# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/); versões seguem [SemVer](https://semver.org/lang/pt-BR/).

## [1.0.0] - 2026-12-01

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
