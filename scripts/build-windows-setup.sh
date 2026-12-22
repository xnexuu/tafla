#!/usr/bin/env bash
# Wraps a built tafla.exe into Tafla-Setup.exe with its licences and writes SHA256SUMS beside it,
# which is what the app's own updater looks for in a GitHub release. Runs in Git Bash.
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <version> <tafla.exe> <output folder>" >&2
  exit 1
fi

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$3"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"
bash "$ROOT/scripts/install-licenses.sh" "$WORK/licenses"
printf '{"version":"%s","channel":"stable"}' "$1" > "$WORK/build.json"

SONORA_VERSION="$1"
SONORA_EXE="$(cygpath -w "$2")"
SONORA_DIST="$(cygpath -w "$OUT")"
SONORA_BUILD_METADATA="$(cygpath -w "$WORK/build.json")"
SONORA_LICENSES="$(cygpath -w "$WORK/licenses")"
SONORA_ARCH=x64compatible
SONORA_SETUP=Tafla-Setup
export SONORA_VERSION SONORA_EXE SONORA_DIST SONORA_BUILD_METADATA SONORA_LICENSES SONORA_ARCH SONORA_SETUP

ISCC="${ISCC:-$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe}"
"$ISCC" "$(cygpath -w "$ROOT/packaging/windows/sonora.iss")"
(cd "$OUT" && sha256sum --text Tafla-Setup.exe > SHA256SUMS && cat SHA256SUMS)
