#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="DB Client"
VERSION="${1:-$(grep -m1 '^version = ' "$ROOT/Cargo.toml" | sed -E 's/version = "([^"]+)"/\1/')}"
VERSION="${VERSION#v}"
ARCH="$(uname -m)"
APP_DIR="$ROOT/target/release/$APP_NAME.app"
DMG_NAME="DB-Client-v${VERSION}-macos-${ARCH}.dmg"
DMG_OUT="$ROOT/target/release/$DMG_NAME"
TMP_DIR="$(mktemp -d)"
STAGE_DIR="$TMP_DIR/stage"
RW_DMG="$TMP_DIR/rw.dmg"
MOUNT_POINT="/Volumes/$APP_NAME"
trap 'hdiutil detach "$MOUNT_POINT" -force >/dev/null 2>&1 || true; rm -rf "$TMP_DIR"' EXIT

if [[ ! -d "$APP_DIR" ]]; then
  echo "App bundle not found at $APP_DIR. Run ./scripts/package-macos.sh first." >&2
  exit 1
fi

echo "1/4 Preparing staging directory..."
mkdir -p "$STAGE_DIR/.background"
ditto "$APP_DIR" "$STAGE_DIR/$APP_NAME.app"
ln -s /Applications "$STAGE_DIR/Applications"

cat <<'TXT' > "$STAGE_DIR/INSTALL.txt"
DB Client — Quick Install (macOS)
=================================

1. Drag "DB Client.app" into the "Applications" folder.
2. Open it from Applications or Spotlight.

Note (unnotarized ad-hoc build):
If macOS Gatekeeper says the app cannot be opened or is from an
unidentified developer:
  - Option A: Right-click -> Open -> Open
  - Option B: System Settings -> Privacy & Security -> Open Anyway
  - Option C: In Terminal run:
      xattr -cr "/Applications/DB Client.app"
TXT

echo "2/4 Generating clean drag-and-drop background..."
python3 - "$STAGE_DIR/.background/background.png" <<'PY'
import math, struct, sys, zlib
from pathlib import Path

W, H = 640, 380
OUT = Path(sys.argv[1])

CREAM = (255, 248, 220, 255)
YELLOW = (255, 222, 0, 255)
INK = (0, 0, 0, 255)

def c01(v): return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)
def blend(dst, src, a):
    inv = 1.0 - a
    return (int(dst[0]*inv + src[0]*a), int(dst[1]*inv + src[1]*a), int(dst[2]*inv + src[2]*a), 255)

def sdf_seg(px, py, ax, ay, bx, by):
    vx, vy = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    t = c01((wx*vx + wy*vy) / (vx*vx + vy*vy))
    return math.hypot(px - (ax + t*vx), py - (ay + t*vy))

rows = bytearray()
for y in range(H):
    rows.append(0)
    for x in range(W):
        px, py = x + 0.5, y + 0.5
        col = CREAM
        # Top yellow accent bar
        if y < 12:
            col = YELLOW
        elif y < 15:
            col = INK
        # Subtle border frame
        if x < 2 or x >= W - 2 or y >= H - 2:
            col = INK
        # Bold brutalist arrow centered between left (175) and right (465) icons
        d_shaft = sdf_seg(px, py, 272, 185, 366, 185) - 4.0
        d_top = sdf_seg(px, py, 344, 165, 368, 185) - 4.0
        d_bot = sdf_seg(px, py, 344, 205, 368, 185) - 4.0
        d = min(d_shaft, d_top, d_bot)
        if d < 1.2:
            col = blend(col, INK, c01(0.5 - d))
        # Subtle shadow under arrow
        ds_shaft = sdf_seg(px, py, 275, 188, 369, 188) - 4.0
        ds_top = sdf_seg(px, py, 347, 168, 371, 188) - 4.0
        ds_bot = sdf_seg(px, py, 347, 208, 371, 188) - 4.0
        ds = min(ds_shaft, ds_top, ds_bot)
        if d >= 1.2 and ds < 1.2:
            col = blend(col, YELLOW, c01(0.5 - ds))
        rows.extend(col)

def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
ihdr = struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)
OUT.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b""))
PY

echo "3/4 Building writable DMG and applying Finder layout..."
hdiutil detach "$MOUNT_POINT" -force >/dev/null 2>&1 || true
hdiutil create -srcfolder "$STAGE_DIR" -volname "$APP_NAME" -fs HFS+ -format UDRW -ov "$RW_DMG" >/dev/null

if hdiutil attach -readwrite -noverify -noautoopen "$RW_DMG" >/dev/null 2>&1; then
  sleep 1
  osascript <<APPLESCRIPT >/dev/null 2>&1 || true
tell application "Finder"
  tell disk "$APP_NAME"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 840, 500}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 96
    set background picture of viewOptions to file ".background:background.png"
    set position of item "$APP_NAME.app" of container window to {175, 185}
    set position of item "Applications" of container window to {465, 185}
    set position of item "INSTALL.txt" of container window to {320, 315}
    close
    open
    update without registering applications
    delay 1
  end tell
end tell
APPLESCRIPT
  sync
  hdiutil detach "$MOUNT_POINT" >/dev/null 2>&1 || hdiutil detach "$MOUNT_POINT" -force >/dev/null 2>&1 || true
fi

echo "4/4 Compressing final DMG..."
rm -f "$DMG_OUT"
hdiutil convert "$RW_DMG" -format UDZO -imagekey zlib-level=9 -o "$DMG_OUT" >/dev/null
shasum -a 256 "$DMG_OUT" > "${DMG_OUT}.sha256"

echo "Done! DMG ready at: $DMG_OUT"
ls -lh "$DMG_OUT" "${DMG_OUT}.sha256"
cat "${DMG_OUT}.sha256"
