#!/usr/bin/env bash
# Cargo's runner on macOS: `cargo run` starts curria-gui from "Curria Dev.app"
# next to the binary, so the Dock keeps its icon. Tests and examples run as they are.
#
#     scripts/run_macos.sh BINARY [ARGS...]
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
binary="$1"
shift

link_into_app() {
  local app="$1"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  ln -f "$binary" "$app/Contents/MacOS/curria-gui"
  cp "$scripts/../packaging/Curria.icns" "$app/Contents/Resources/"
  "$scripts/write_info_plist.sh" "$app" "Curria Dev" app.curria.Curria.dev 0.0.0
}

if [[ "$(basename "$binary")" == curria-gui ]]; then
  app="$(cd "$(dirname "$binary")" && pwd)/Curria Dev.app"
  link_into_app "$app"
  binary="$app/Contents/MacOS/curria-gui"
fi
exec "$binary" "$@"
