#!/usr/bin/env bash
# Builds the release zips from the repository.
#
#   scripts/package.sh [--exe path/to/Fruitcraft.exe] [--out dir] [--version X.Y.Z]
#
# Without --exe the Windows launcher is cross-compiled first
# (rustup target x86_64-pc-windows-gnu + mingw-w64 are required).
#
# Output:
#   <out>/fruitcraft-v<version>-windows.zip   Fruitcraft/ {Fruitcraft.exe, engine/, data/, docs}
#   <out>/fruitcraft-v<version>-linux.zip     Fruitcraft/ {Fruitcraft, fruitcraft.py, labels/, game/{engine,data}, docs}
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/dist"
EXE=""
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/launcher/windows/Cargo.toml" | head -n1)"

while [ $# -gt 0 ]; do
  case "$1" in
    --exe) EXE="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    --version) VERSION="$2"; shift 2 ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

for f in game/data/main.lua game/data/main.lu game/engine/Corona.Shell.exe game/engine/CoronaLabs.Corona.Native.dll; do
  [ -f "$ROOT/$f" ] || { echo "missing $f" >&2; exit 1; }
done
if [ -e "$ROOT/game/data/resource.car" ]; then
  echo "game/data/resource.car must not be shipped (it forces a portrait 320x480 window)" >&2
  exit 1
fi

if [ -z "$EXE" ]; then
  (cd "$ROOT/launcher/windows" && cargo build --release --locked --target x86_64-pc-windows-gnu)
  TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/launcher/windows/target}"
  EXE="$TARGET_DIR/x86_64-pc-windows-gnu/release/Fruitcraft.exe"
fi
[ -f "$EXE" ] || { echo "launcher not found: $EXE" >&2; exit 1; }

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

copy_game() { # $1 = destination folder that receives engine/ and data/
  mkdir -p "$1"
  cp -a "$ROOT/game/engine" "$1/engine"
  cp -a "$ROOT/game/data" "$1/data"
  find "$1" -name '.fruitcraft-write-test*' -delete
}

# ---------------------------------------------------------------- Windows
W="$STAGE/windows/Fruitcraft"
mkdir -p "$W"
cp "$EXE" "$W/Fruitcraft.exe"
copy_game "$W"
cp "$ROOT/docs/README-windows.txt" "$W/README.txt"
cp "$ROOT/LICENSE-Solar2D.txt" "$ROOT/NOTICE.md" "$W/"
WZIP="$OUT/fruitcraft-v$VERSION-windows.zip"
rm -f "$WZIP"
(cd "$STAGE/windows" && zip -q -r -9 -X "$WZIP" Fruitcraft)

# ---------------------------------------------------------------- Linux
L="$STAGE/linux/Fruitcraft"
mkdir -p "$L"
cp "$ROOT/launcher/linux/Fruitcraft" "$ROOT/launcher/linux/fruitcraft.py" "$L/"
chmod 755 "$L/Fruitcraft" "$L/fruitcraft.py"
cp -a "$ROOT/launcher/linux/labels" "$L/labels"
copy_game "$L/game"
cp "$ROOT/docs/README-linux.txt" "$L/README.txt"
cp "$ROOT/LICENSE-Solar2D.txt" "$ROOT/NOTICE.md" "$L/"
LZIP="$OUT/fruitcraft-v$VERSION-linux.zip"
rm -f "$LZIP"
(cd "$STAGE/linux" && zip -q -r -9 -X "$LZIP" Fruitcraft)

(cd "$OUT" && sha256sum "$(basename "$WZIP")" "$(basename "$LZIP")" > "fruitcraft-v$VERSION-SHA256SUMS.txt")
ls -l "$WZIP" "$LZIP"
cat "$OUT/fruitcraft-v$VERSION-SHA256SUMS.txt"
