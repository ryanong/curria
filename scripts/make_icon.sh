#!/usr/bin/env bash
# Draw packaging/Curria.icns from packaging/icon.svg.
# Needs rsvg-convert (brew install librsvg). Run it after changing the SVG.
set -euo pipefail

cd "$(dirname "$0")/.."
iconset="$(mktemp -d)/Curria.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  rsvg-convert -w "$size" -h "$size" packaging/icon.svg -o "$iconset/icon_${size}x${size}.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) packaging/icon.svg -o "$iconset/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$iconset" -o packaging/Curria.icns
rm -rf "$(dirname "$iconset")"
echo packaging/Curria.icns
