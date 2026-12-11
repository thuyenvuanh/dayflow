#!/usr/bin/env bash
# OPS-3: app icon from the hand-tuned SVGs in crates/dayflow-app/assets/icon/
# (design: docs/design/icons/, direction A "sun rising from a wave"; 16/24/32/48
# are drawn per size, 256 is the master). Writes assets/dayflow.{ico,png} and the
# raw 64x64 RGBA used for the window icon.
# Needs ImageMagick (`convert`) and an SVG rasteriser: `rsvg-convert`, or set
# SVGR to a tool called as `$SVGR in.svg out.png size` (e.g.
# `SVGR="node scripts/svg-to-png.js"`). Re-run after changing an SVG.
set -euo pipefail
cd "$(dirname "$0")/.."
out=crates/dayflow-app/assets
src=$out/icon
tmp=$(mktemp -d)
render() { # in.svg out.png size
  if [[ -n "${SVGR:-}" ]]; then $SVGR "$1" "$2" "$3"; else rsvg-convert -w "$3" -h "$3" -o "$2" "$1"; fi
}
for s in 16 24 32 48 256; do render "$src/dayflow-$s.svg" "$tmp/$s.png" "$s"; done
cp "$tmp/256.png" "$out/dayflow.png"
convert "$tmp/256.png" "$tmp/48.png" "$tmp/32.png" "$tmp/24.png" "$tmp/16.png" "$out/dayflow.ico"
# Raw 64x64 RGBA for the window icon (no image decoder needed at runtime).
convert "$tmp/256.png" -resize 64x64 -depth 8 "rgba:$out/dayflow-64.rgba"
rm -rf "$tmp"
ls -l "$out"
