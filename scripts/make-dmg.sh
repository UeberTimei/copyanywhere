#!/bin/sh
# Packs a macOS binary into CopyAnywhere.app and a drag-to-install DMG.
# usage: scripts/make-dmg.sh <binary> <version, no leading v> <out.dmg>
set -eu
binary=$1 version=$2 out=$3
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="$stage/dmg/CopyAnywhere.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/copyanywhere"
chmod 755 "$app/Contents/MacOS/copyanywhere"

# the app icon: sips turns the 256px .ico into a PNG, then an .icns
sips -s format png crates/app/assets/copyanywhere.ico --out "$stage/icon.png" >/dev/null
sips -s format icns "$stage/icon.png" --out "$app/Contents/Resources/copyanywhere.icns" >/dev/null

# LSUIElement: a tray app, so no Dock icon or app menu
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>CopyAnywhere</string>
  <key>CFBundleDisplayName</key><string>CopyAnywhere</string>
  <key>CFBundleIdentifier</key><string>io.github.uebertimei.copyanywhere</string>
  <key>CFBundleExecutable</key><string>copyanywhere</string>
  <key>CFBundleIconFile</key><string>copyanywhere</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# ad-hoc signature: not a Developer ID, but a bundle must be consistently signed to launch on Apple silicon
codesign --force --deep --sign - "$app"
ln -s /Applications "$stage/dmg/Applications"
hdiutil create -volname CopyAnywhere -srcfolder "$stage/dmg" -format UDZO -ov "$out" >/dev/null
