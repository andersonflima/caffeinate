#!/usr/bin/env bash
# stage-package.sh <vX.Y.Z> <sha256> <caffeinate-X.Y.Z-arm64.dmg> <pasta-nova>: monta o pacote npm privado @andersonflima/caffeinate com o DMG notarizado. Confere o SHA-256 antes de copiar.
set -euo pipefail

tag=${1:?expected release tag}
sha256=${2:?expected SHA-256}
dmg=${3:?expected DMG path}
output=${4:?expected new package directory}
if [[ ! "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ || ! "$sha256" =~ ^[a-f0-9]{64}$ ]]; then
  echo 'Expected a vX.Y.Z tag and a lowercase SHA-256 digest.' >&2
  exit 1
fi

version=${tag#v}
file="caffeinate-${version}-arm64.dmg"
if [[ "${dmg##*/}" != "$file" ]]; then
  echo "Expected release asset $file" >&2
  exit 1
fi
printf '%s  %s\n' "$sha256" "$dmg" | shasum -a 256 --check

root=$(cd -- "$(dirname -- "$0")/.." && pwd)
mkdir -- "$output"
cp -- "$dmg" "$output/$file"
cp -- "$root/npm/caffeinate-install.cjs" "$root/LICENSE" "$output/"
printf '{"file":"%s","sha256":"%s"}\n' "$file" "$sha256" > "$output/manifest.json"
cat > "$output/package.json" <<JSON
{
  "name": "@andersonflima/caffeinate",
  "version": "$version",
  "description": "Notarized Caffeinate app installer for Apple Silicon",
  "license": "MIT",
  "repository": {
    "type": "git",
    "url": "https://github.com/andersonflima/caffeinate.git"
  },
  "os": ["darwin"],
  "cpu": ["arm64"],
  "bin": {"caffeinate-install": "caffeinate-install.cjs"},
  "files": ["caffeinate-install.cjs", "manifest.json", "$file", "LICENSE"],
  "publishConfig": {"registry": "https://npm.pkg.github.com", "access": "restricted"}
}
JSON
