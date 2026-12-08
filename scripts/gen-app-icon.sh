#!/usr/bin/env bash
# OPS-3: temporary app icon (owner decision Q8): Octicon `calendar` in white on
# the Primer accent color. Writes crates/dayflow-app/assets/dayflow.{ico,png,rgba}.
# Needs ImageMagick (`convert`) and an SVG rasteriser: `rsvg-convert`, or set
# SVGR to a tool called as `$SVGR in.svg out.png size` (e.g. a 10-line resvg
# program). Re-run after changing the glyph or colors.
set -euo pipefail
cd "$(dirname "$0")/.."
out=crates/dayflow-app/assets
glyph=$(sed -n 's/.*<path d="\([^"]*\)".*/\1/p' crates/dayflow-app/src/ui/kit/icons/calendar.svg)
tmp=$(mktemp -d)
cat > "$tmp/icon.svg" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">
  <rect x="8" y="8" width="240" height="240" rx="52" fill="#0969da"/>
  <g transform="translate(48 44) scale(10)"><path fill="#ffffff" d="$glyph"/></g>
</svg>
SVG
if [[ -n "${SVGR:-}" ]]; then
  "$SVGR" "$tmp/icon.svg" "$out/dayflow.png" 256
else
  rsvg-convert -w 256 -h 256 -o "$out/dayflow.png" "$tmp/icon.svg"
fi
convert "$out/dayflow.png" -define icon:auto-resize=256,48,32,24,16 "$out/dayflow.ico"
# Raw 64x64 RGBA for the window icon (no image decoder needed at runtime).
convert "$out/dayflow.png" -resize 64x64 -depth 8 "rgba:$out/dayflow-64.rgba"
rm -rf "$tmp"
ls -l "$out"
