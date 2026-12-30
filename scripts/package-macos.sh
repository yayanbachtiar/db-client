#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Latch"
BUNDLE_ID="com.yayanbachtiar.db-client"
VERSION="$(grep -m1 '^version = ' "$ROOT/Cargo.toml" | sed -E 's/version = "([^"]+)"/\1/')"
ICON_SVG="$ROOT/assets/brand/latch-glass.svg"
APP_DIR="$ROOT/target/release/$APP_NAME.app"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "1/4 Building release binary..."
cargo build --release --manifest-path "$ROOT/Cargo.toml"

echo "2/4 Rendering Latch AppIcon.icns from $ICON_SVG..."
if command -v rsvg-convert >/dev/null 2>&1; then
  rsvg-convert -w 1024 -h 1024 "$ICON_SVG" -o "$TMP_DIR/AppIcon.png"
elif command -v magick >/dev/null 2>&1; then
  magick -background none "$ICON_SVG" -resize 1024x1024 "$TMP_DIR/AppIcon.png"
else
  echo "Error: install librsvg (rsvg-convert) or ImageMagick (magick) to render $ICON_SVG" >&2
  exit 1
fi

ICONSET="$TMP_DIR/AppIcon.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z "$s" "$s" "$TMP_DIR/AppIcon.png" --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  s2=$((s * 2))
  sips -z "$s2" "$s2" "$TMP_DIR/AppIcon.png" --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done

echo "3/4 Assembling $APP_DIR..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/AppIcon.icns"
cp "$ROOT/target/release/db-client" "$APP_DIR/Contents/MacOS/db-client"
chmod +x "$APP_DIR/Contents/MacOS/db-client"
printf 'APPL????' > "$APP_DIR/Contents/PkgInfo"

cat <<PLIST > "$APP_DIR/Contents/Info.plist"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>db-client</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$APP_NAME</string>
    <key>CFBundleDisplayName</key>
    <string>$APP_NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST

echo "4/4 Ad-hoc signing..."
codesign --force --deep --sign - "$APP_DIR"
codesign --verify --verbose "$APP_DIR"
echo "Done! App bundle ready at: $APP_DIR"
