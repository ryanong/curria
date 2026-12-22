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
  cargo build --release --locked -p curria-gui
}

write_notices() {
  cargo about generate --workspace --features rekordbox,traktor about.hbs \
    -o "$output_dir/THIRD_PARTY_LICENSES.html"
}

write_info_plist() {
  cat > "$1/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Curria</string>
  <key>CFBundleDisplayName</key><string>Curria</string>
  <key>CFBundleIdentifier</key><string>${bundle_id}</string>
  <key>CFBundleExecutable</key><string>curria-gui</string>
  <key>CFBundleIconFile</key><string>Curria</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>Curria writes your sets and tags to Music when you ask it to.</string>
</dict>
</plist>
PLIST
}

assemble_app() {
  local app="$output_dir/Curria.app"
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp target/release/curria-gui "$app/Contents/MacOS/"
  cp LICENSE "$output_dir/THIRD_PARTY_LICENSES.html" packaging/Curria.icns "$app/Contents/Resources/"
  write_info_plist "$app"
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
write_notices
assemble_app
make_disk_image
