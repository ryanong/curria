#!/usr/bin/env bash
# Write the Info.plist of a Curria.app.
#
#     scripts/write_info_plist.sh APP NAME BUNDLE_ID VERSION
set -euo pipefail

app="$1"
name="$2"
bundle_id="$3"
version="$4"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>${name}</string>
  <key>CFBundleDisplayName</key><string>${name}</string>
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
