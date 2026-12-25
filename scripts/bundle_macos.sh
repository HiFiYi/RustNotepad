#!/bin/sh
# Build a signed (ad-hoc) macOS .app bundle and DMG from the release binary.
# Usage: scripts/bundle_macos.sh
set -eu
cd "$(dirname "$0")/.."

APP_NAME="RustNotepad"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
if [ -z "$VERSION" ]; then
  echo "Could not read the package version from Cargo.toml" >&2
  exit 1
fi
DIST="dist"
APP="$DIST/$APP_NAME.app"
BIN="target/release/rustnotepad"

if [ ! -x "$BIN" ]; then
  echo "Release binary not found. Run 'cargo build --release' first." >&2
  exit 1
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/rustnotepad"
cp "assets/icon.png" "$APP/Contents/Resources/icon.png"

# Build AppIcon.icns from the 1024px master if available, otherwise render it.
MASTER="/tmp/rustnotepad_icon_1024.png"
if [ ! -f "$MASTER" ]; then
  python3 scripts/gen_icon.py "$MASTER" 1024
fi
ICONSET="/tmp/RustNotepad.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z $size $size "$MASTER" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  dbl=$((size * 2))
  sips -z $dbl $dbl "$MASTER" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key><string>${APP_NAME}</string>
  <key>CFBundleIdentifier</key><string>com.rustnotepad.desktop</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleExecutable</key><string>rustnotepad</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleSignature</key><string>RNOT</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSHumanReadableCopyright</key><string>MIT License · Built with Rust, egui and syntect</string>
</dict>
</plist>
PLIST
printf 'APPL????' > "$APP/Contents/PkgInfo"

# Ad-hoc sign so the bundle launches cleanly on Apple Silicon.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

# DMG for easy sharing.
rm -f "$DIST/${APP_NAME}-${VERSION}-macOS.dmg"
hdiutil create -quiet -volname "$APP_NAME" -srcfolder "$APP" -ov -format UDZO "$DIST/${APP_NAME}-${VERSION}-macOS.dmg" >/dev/null
echo "Built $APP"
echo "Built $DIST/${APP_NAME}-${VERSION}-macOS.dmg"
