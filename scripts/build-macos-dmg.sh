#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <version> <tafla> <output folder>" >&2
  exit 1
fi

VERSION="$1"
EXE="$2"
OUT="$3"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="$OUT/Tafla-macos.dmg"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

APP="$WORK/image/Tafla.app"
RESOURCES="$APP/Contents/Resources"
mkdir -p "$OUT" "$APP/Contents/MacOS" "$RESOURCES"
install -m 755 "$EXE" "$APP/Contents/MacOS/tafla"
install -m 644 "$ROOT/packaging/macos/tafla.icns" "$RESOURCES/tafla.icns"
printf '{"version":"%s","channel":"stable"}' "$VERSION" > "$RESOURCES/sonora-build.json"
bash "$ROOT/scripts/install-licenses.sh" "$RESOURCES/licenses"
sed "s/@VERSION@/$VERSION/g" "$ROOT/packaging/macos/Info.plist" > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"

codesign --force --sign - "$APP"
codesign --verify --strict --verbose=2 "$APP"
test "$(lipo -archs "$APP/Contents/MacOS/tafla")" = arm64
if [ "$(uname -m)" = arm64 ]; then
  "$APP/Contents/MacOS/tafla" --version | grep -F "$VERSION"
fi

ln -s /Applications "$WORK/image/Applications"
MEGABYTES="$(du -ms "$WORK/image" | cut -f1)"
for attempt in 1 2 3; do
  if hdiutil create -volname Tafla -srcfolder "$WORK/image" \
    -size "$((MEGABYTES + 128))m" -format UDZO -ov "$IMAGE"; then
    break
  fi
  if [ "$attempt" -eq 3 ]; then
    exit 1
  fi
  sleep 10
done
hdiutil verify "$IMAGE"
