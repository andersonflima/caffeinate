# Publicar o Caffeinate no npm privado / Publishing to the private npm registry

O app notarizado é gerado **no Mac do dono** (a identidade *Developer ID* e o perfil de notarização ficam no keychain dele; nada disso vai para o CI nem para o repositório). O CI só confere o SHA-256 e publica.

1. `main` com a versão (Cargo.toml e package.json iguais); tag anotada `vX.Y.Z` no `main`. O push da tag dispara o workflow **Release** (instaladores *sem assinatura* para macOS universal, Windows e Linux, e o release).
2. No Mac: `git fetch --tags && scripts/release-macos.sh vX.Y.Z --upload` — recusa uma tag que não seja ancestral de `origin/main` e compila (com `nice`), assina com a identidade existente, notariza (`notarytool`, perfil `animus-notary`), faz `stapler staple`/`validate`, confere `spctl ... source=Notarized Developer ID`, renomeia para `caffeinate-X.Y.Z-arm64.dmg` (**sem espaços**: `gh release upload` não renomeia de forma confiável um caminho com espaço) e anexa ao release. Imprime o **SHA-256**.
3. Actions → **Publish macOS npm package** → *Run workflow* em `main` com `tag` e `sha256`. Ele baixa o DMG do release, confere o SHA-256, monta o pacote (`npm/stage-package.sh`) e publica `@andersonflima/caffeinate@X.Y.Z` em `https://npm.pkg.github.com` com o `GITHUB_TOKEN` (`packages: write`).
4. Conferência: `npm view @andersonflima/caffeinate version dist.integrity --registry=https://npm.pkg.github.com` (com token `read:packages`), `caffeinate-install --dir <pasta temporária>` e `spctl -a -vv` no app instalado.

Se faltar credencial de notarização, **pare e reporte**: este fluxo nunca cria uma. Reverter = nova versão (um pacote publicado não é reescrito).

**Por que o `.app` é notarizado e grampeado antes do DMG**: o `stapler` grampeia só o que recebe. Se só o DMG fosse grampeado, o app copiado para `/Applications` ficaria sem ticket e o Gatekeeper dependeria da rede. O `release-macos.sh` notariza e grampeia o `.app`, monta o DMG do app já grampeado, notariza e grampeia o DMG, e confere (montado só leitura) `stapler validate`, `codesign --verify` e `spctl -t exec` no app **dentro** do DMG.

**Verificação manual do `--quit` (antes de publicar uma versão que mude o instalador)**: o teste automático confere o AppleScript enviado (`tell application "<caminho do app>" to quit`), mas só um Mac com a interface fora de sandbox prova que ele fecha **só aquela cópia**. Num Mac com o app aberto numa pasta temporária (`TMPDIR` e `CAFFEINATE_DATA_DIR` próprios), rode `caffeinate-install --quit --dir <essa pasta>` e confirme que a cópia do usuário (se houver outra) continua aberta.
