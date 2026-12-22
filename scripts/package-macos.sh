#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="DB Client"
BUNDLE_ID="com.yayanbachtiar.db-client"
VERSION="0.1.0"
APP_DIR="$ROOT/target/release/$APP_NAME.app"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "1/4 Building release binary..."
cargo build --release --manifest-path "$ROOT/Cargo.toml"

echo "2/4 Generating Neo-Brutalist AppIcon.icns..."
python3 - "$TMP_DIR/AppIcon.png" <<'PY'
import math, struct, sys, zlib
from pathlib import Path

SIZE = 1024
OUT = Path(sys.argv[1])

def sdf_rr(px, py, cx, cy, hw, hh, r):
    dx = abs(px - cx) - (hw - r)
    dy = abs(py - cy) - (hh - r)
    return math.hypot(max(dx, 0.0), max(dy, 0.0)) + min(max(dx, dy), 0.0) - r

def blend(dst, src, a):
    inv = 1.0 - a
    return (int(dst[0]*inv + src[0]*a), int(dst[1]*inv + src[1]*a), int(dst[2]*inv + src[2]*a), int(min(255, dst[3] + a*(255 - dst[3]))))

def c01(v): return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)

CREAM, YELLOW, MINT, SKY, INK = (255,253,245), (255,225,53), (124,243,176), (147,197,253), (17,17,17)
rows = bytearray()
for y in range(SIZE):
    rows.append(0)
    for x in range(SIZE):
        px, py, col = x + 0.5, y + 0.5, (0,0,0,0)
        d_sh = sdf_rr(px, py, 526, 526, 405, 405, 168)
        if d_sh < 1.5: col = blend(col, INK, c01(0.5 - d_sh))
        d_bg = sdf_rr(px, py, 496, 496, 405, 405, 168)
        if d_bg < 1.5: col = blend(col, CREAM, c01(0.5 - d_bg))
        bd = abs(d_bg + 18) - 18
        if bd < 1.5: col = blend(col, INK, c01(0.5 - bd))
        for cy, fill in ((638, SKY), (500, MINT), (362, YELLOW)):
            ds = sdf_rr(px, py, 514, cy + 18, 225, 48, 26)
            if ds < 1.5: col = blend(col, INK, c01(0.5 - ds))
            df = sdf_rr(px, py, 496, cy, 225, 48, 26)
            if df < 1.5: col = blend(col, fill, c01(0.5 - df))
            db = abs(df + 11) - 11
            if db < 1.5: col = blend(col, INK, c01(0.5 - db))
            dot = math.hypot(px - 332, py - cy) - 14
            if dot < 1.5: col = blend(col, INK, c01(0.5 - dot))
            bar = sdf_rr(px, py, 520, cy, 130, 9, 4.5)
            if bar < 1.5: col = blend(col, INK, c01(0.5 - bar))
        rows.extend(col)

def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
OUT.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b""))
PY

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
