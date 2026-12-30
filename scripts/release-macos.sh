#!/usr/bin/env bash
# release-macos.sh vX.Y.Z [--upload]: gera, notariza e confere o DMG arm64 do Caffeinate NO MAC DO DONO (a identidade Developer ID e o perfil de notarizacao ficam no keychain deste Mac; nada
# disso vai para o CI nem para o repositorio). Passos, como o do agents-hud:
#   1. worktree temporario da tag (o diretorio do repositorio nao e tocado);
#   2. `tauri build --bundles dmg --target aarch64-apple-darwin` com APPLE_SIGNING_IDENTITY (o tauri assina o app e o dmg; sem APPLE_ID ele NAO notariza);
#   3. `xcrun notarytool submit --keychain-profile <perfil> --wait` (tem de dar Accepted), `stapler staple` e `stapler validate`, `spctl -a -vv -t install` (tem de dar Notarized Developer ID);
#   4. renomeia o DMG para caffeinate-X.Y.Z-arm64.dmg (sem espaco: o `gh release upload` nao renomeia de forma confiavel um caminho com espaco), imprime o SHA-256;
#   5. com --upload: `gh release upload vX.Y.Z` (o release ja existe, criado pelo workflow Release no push da tag).
# Variaveis: APPLE_SIGNING_IDENTITY (padrao "Developer ID Application: Anderson Espindola (W395FZKTJ7)"), NOTARY_PROFILE (padrao animus-notary), OUT_DIR (padrao ./dist).
# E uma compilacao pesada (alguns minutos de CPU): roda com nice e CARGO_BUILD_JOBS=2, e o worktree e o alvo do cargo temporarios sao apagados no fim.
set -euo pipefail

tag=${1:?uso: release-macos.sh vX.Y.Z [--upload]}
upload=0; [[ "${2:-}" == "--upload" ]] && upload=1
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Expected a vX.Y.Z tag.' >&2; exit 1; }
check_only=${RELEASE_CHECK_ONLY:-0}   # so os testes: roda as guardas de tag e sai (sem Mac, sem keychain, sem build)
[[ $check_only == 1 || ( "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ) ]] || { echo 'Run on an Apple Silicon Mac.' >&2; exit 1; }
identity=${APPLE_SIGNING_IDENTITY:-"Developer ID Application: Anderson Espindola (W395FZKTJ7)"}
profile=${NOTARY_PROFILE:-animus-notary}
version=${tag#v}
repo=$(cd -- "$(dirname -- "$0")/.." && pwd)
out=${OUT_DIR:-"$repo/dist"}; mkdir -p "$out"

git -C "$repo" rev-parse -q --verify "refs/tags/$tag" >/dev/null || { echo "Tag $tag not found locally (git fetch --tags)." >&2; exit 1; }
# so se publica o que esta em main: a tag tem de ser ancestral de origin/main (um commit fora de main nunca vira release)
git -C "$repo" fetch -q origin main --tags || { echo 'Could not fetch origin/main.' >&2; exit 1; }
git -C "$repo" merge-base --is-ancestor "refs/tags/$tag" refs/remotes/origin/main || { echo "Tag $tag is not an ancestor of origin/main: refusing to release it." >&2; exit 1; }
[[ $check_only == 1 ]] && { echo "tag $tag ok (ancestor of origin/main)"; exit 0; }
security find-identity -v -p codesigning | grep -qF "$identity" || { echo "Signing identity not in the keychain: $identity" >&2; exit 1; }
xcrun notarytool history --keychain-profile "$profile" >/dev/null 2>&1 || { echo "Notary keychain profile '$profile' not usable: stop (no new credential is created here)." >&2; exit 1; }

work=$(mktemp -d "${TMPDIR:-/tmp}/caffeinate-release.XXXXXX")
cleanup() { git -C "$repo" worktree remove --force "$work/src" >/dev/null 2>&1 || true; rm -rf -- "$work"; }
trap cleanup EXIT
git -C "$repo" worktree add --detach "$work/src" "$tag" >/dev/null
cd "$work/src"
[[ "$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)" == "$version" ]] || { echo "Cargo.toml version does not match $tag." >&2; exit 1; }

export CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$work/target" APPLE_SIGNING_IDENTITY="$identity"
nice -n 10 npm ci --ignore-scripts
nice -n 10 npx tauri build --bundles dmg --target aarch64-apple-darwin
built=$(ls "$work"/target/aarch64-apple-darwin/release/bundle/dmg/*.dmg | head -1)
[[ -f "$built" ]] || { echo 'DMG not produced.' >&2; exit 1; }

file="caffeinate-${version}-arm64.dmg"
cp -- "$built" "$out/$file"
dmg="$out/$file"
xcrun notarytool submit "$dmg" --keychain-profile "$profile" --wait | tee "$work/notary.log"
grep -q 'status: Accepted' "$work/notary.log" || { echo 'Notarization was not accepted.' >&2; exit 1; }
xcrun stapler staple "$dmg"
xcrun stapler validate "$dmg"
spctl -a -vv -t install "$dmg" 2>&1 | tee "$work/spctl.log"
grep -q 'source=Notarized Developer ID' "$work/spctl.log" || { echo 'spctl did not report Notarized Developer ID.' >&2; exit 1; }
sha=$(shasum -a 256 "$dmg" | cut -d' ' -f1)
echo "DMG: $dmg"
echo "SHA-256: $sha"
if [[ $upload == 1 ]]; then
  gh release upload "$tag" "$dmg" --repo andersonflima/caffeinate --clobber
  echo "Uploaded $file to release $tag."
fi
