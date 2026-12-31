#!/usr/bin/env bash
# Build Curria.app and a drag-to-Applications disk image for this Mac's
# architecture.
#
#     scripts/bundle_macos.sh [OUTPUT_DIR]
#
# Writes OUTPUT_DIR/Curria.app and OUTPUT_DIR/Curria-<version>-macos-<arch>.dmg
# (default: target/dist). The app is ad-hoc signed, not notarized: there is no
# Apple Developer account. Model files are not bundled; the app downloads them.
# Needs cargo-about (cargo install cargo-about --features cli).
set -euo pipefail

cd "$(dirname "$0")/.."
output_dir="${1:-target/dist}"
bundle_id="${CURRIA_BUNDLE_ID:-app.curria.Curria}"
arch="$(uname -m)"
version="$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "curria-gui"))')"

build_binary() {
  # Marks the build a release, so Settings does not call it Dev.
  # Keeps this Mac's home folder out of the paths in panic messages.
  CURRIA_RELEASE=1 RUSTFLAGS="--remap-path-prefix=$HOME=/build" \
    cargo build --release --locked -p curria-gui
}

require_no_home_paths() {
  if grep -aqF "$HOME/" target/release/curria-gui; then
    echo "The built app contains paths under $HOME." >&2
    exit 1
  fi
}

write_notices() {
  cargo about generate --workspace --features rekordbox,traktor about.hbs \
    -o "$output_dir/THIRD_PARTY_LICENSES.html"
}

assemble_app() {
  local app="$output_dir/Curria.app"
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp target/release/curria-gui "$app/Contents/MacOS/"
  cp LICENSE "$output_dir/THIRD_PARTY_LICENSES.html" packaging/Curria.icns "$app/Contents/Resources/"
  scripts/write_info_plist.sh "$app" Curria "$bundle_id" "$version"
  codesign --force --deep --sign - "$app"
  codesign --verify --deep --strict "$app"
}

make_disk_image() {
  local staging="$output_dir/dmg"
  local image="$output_dir/Curria-${version}-macos-${arch}.dmg"
  rm -rf "$staging" "$image"
  mkdir -p "$staging"
  cp -R "$output_dir/Curria.app" "$staging/"
  cp LICENSE "$output_dir/THIRD_PARTY_LICENSES.html" "$staging/"
  ln -s /Applications "$staging/Applications"
  hdiutil create -volname "Curria ${version}" -srcfolder "$staging" \
    -fs HFS+ -format UDZO -ov "$image" >/dev/null
  rm -rf "$staging"
  echo "$image"
}

mkdir -p "$output_dir"
build_binary
require_no_home_paths
write_notices
assemble_app
make_disk_image
