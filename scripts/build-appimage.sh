#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <version> <tafla> <output folder>" >&2
  exit 1
fi

VERSION="$1"
EXE="$(readlink -f "$2")"
mkdir -p "$3"
OUT="$(readlink -f "$3")"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ID=io.github.xnexuu.tafla

LINUXDEPLOY=https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1
APPIMAGETOOL=https://github.com/AppImage/appimagetool/releases/download/1.9.1
RUNTIME=https://github.com/AppImage/type2-runtime/releases/download/20251108

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64)
    LINUXDEPLOY_SUM=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
    APPIMAGETOOL_SUM=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    RUNTIME_SUM=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    ;;
  aarch64)
    LINUXDEPLOY_SUM=620095110d693282b8ebeb244a95b5e911cf8f65f76c88b4b47d16ae6346fcff
    APPIMAGETOOL_SUM=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    RUNTIME_SUM=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
    ;;
  *)
    echo "no AppImage tools for $ARCH" >&2
    exit 1
    ;;
esac

export ARCH APPIMAGE_EXTRACT_AND_RUN=1
IMAGE="Tafla-$ARCH.AppImage"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

fetch() {
  curl -fsSL --retry 3 -o "$2" "$1"
  echo "$3  $2" | sha256sum --check --quiet
  chmod +x "$2"
}
fetch "$LINUXDEPLOY/linuxdeploy-$ARCH.AppImage" "$WORK/linuxdeploy" "$LINUXDEPLOY_SUM"
fetch "$APPIMAGETOOL/appimagetool-$ARCH.AppImage" "$WORK/appimagetool" "$APPIMAGETOOL_SUM"
fetch "$RUNTIME/runtime-$ARCH" "$WORK/runtime" "$RUNTIME_SUM"

APPDIR="$WORK/AppDir"
install -Dm755 "$EXE" "$APPDIR/usr/bin/tafla"
printf '{"version":"%s","channel":"stable"}' "$VERSION" > "$APPDIR/usr/bin/sonora-build.json"
mkdir -p "$APPDIR/usr/share/icons"
cp -R "$ROOT/packaging/linux/icons/hicolor" "$APPDIR/usr/share/icons/"
cp "$ROOT/assets/windows/sonora.svg" "$WORK/$ID.svg"
bash "$ROOT/scripts/install-licenses.sh" "$APPDIR/usr/share/doc/tafla"

mkdir -p "$APPDIR/usr/share/metainfo"
sed -e "s/@VERSION@/$VERSION/" -e "s/@DATE@/$(date -u +%F)/" \
  "$ROOT/packaging/linux/$ID.appdata.xml" > "$APPDIR/usr/share/metainfo/$ID.appdata.xml"

cp "$ROOT/packaging/linux/$ID.desktop" "$WORK/$ID.desktop"
{
  echo "X-AppImage-Name=Tafla"
  echo "X-AppImage-Version=$VERSION"
  echo "X-AppImage-Arch=$ARCH"
  echo "X-AppImage-Homepage=https://github.com/xnexuu/tafla"
} >> "$WORK/$ID.desktop"
desktop-file-validate "$WORK/$ID.desktop"

"$WORK/linuxdeploy" \
  --appdir "$APPDIR" \
  --executable "$APPDIR/usr/bin/tafla" \
  --desktop-file "$WORK/$ID.desktop" \
  --icon-file "$WORK/$ID.svg"
cp --remove-destination "$ROOT/packaging/linux/icons/hicolor/256x256/apps/$ID.png" "$APPDIR/$ID.png"
rm -f "$APPDIR"/usr/lib/libvulkan.so.1*

env -u VERSION "$WORK/appimagetool" --no-appstream --runtime-file "$WORK/runtime" \
  "$APPDIR" "$OUT/$IMAGE"

(cd "$WORK" && "$OUT/$IMAGE" --appimage-extract > /dev/null)
UNPACKED="$WORK/squashfs-root"
test -x "$UNPACKED/usr/bin/tafla"
test -f "$UNPACKED/$ID.desktop"
test -f "$UNPACKED/$ID.png"
test -f "$UNPACKED/usr/share/doc/tafla/LICENSE"
test -f "$UNPACKED/usr/share/doc/tafla/THIRD-PARTY.md"
test ! -e "$UNPACKED/usr/lib/libvulkan.so.1"
"$OUT/$IMAGE" --version | grep -F "$VERSION"
