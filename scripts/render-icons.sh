#!/bin/bash
# Renders every icon from the SVG sources in assets/icons (needs rsvg-convert).
#   app icon  -> assets/icons/app-icon.png (1024) -> `tauri icon` -> src-tauri/icons/*
#   tray      -> src-tauri/icons/tray/<state>-{template,light,dark}@{1x,2x}.png
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/assets/icons"
TRAY="$ROOT/src-tauri/icons/tray"
mkdir -p "$TRAY"

rsvg-convert -w 1024 -h 1024 "$SRC/app-icon.svg" -o "$SRC/app-icon.png"

for state in holding idle paused; do
  svg="$SRC/tray-$state.svg"
  # template (macOS, black + alpha), light taskbar (dark glyph), dark taskbar (light glyph)
  for variant in template light dark; do
    case "$variant" in
      template) color="#000000" ;;
      light) color="#1F1F1F" ;;
      dark) color="#F5F5F5" ;;
    esac
    tmp="$(mktemp -d)"
    sed "s/#000/$color/g" "$svg" > "$tmp/icon.svg"
    rsvg-convert -w 18 -h 18 "$tmp/icon.svg" -o "$TRAY/$state-$variant.png"
    rsvg-convert -w 36 -h 36 "$tmp/icon.svg" -o "$TRAY/$state-$variant@2x.png"
    rsvg-convert -w 64 -h 64 "$tmp/icon.svg" -o "$TRAY/$state-$variant@64.png"
  done
done
echo "tray icons -> $TRAY"
