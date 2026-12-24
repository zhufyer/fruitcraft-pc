#!/usr/bin/env bash
# Builds the release zips from the repository.
#
#   scripts/package.sh [--exe path/to/Fruitcraft.exe] [--setup path/to/fruitcraft-setup.exe]
#                      [--out dir] [--version X.Y.Z] [--only windows|linux]
#
# Without --exe / --setup the Windows launcher and the setup program are
# cross-compiled first (rustup target x86_64-pc-windows-gnu + mingw-w64).
#
# Output:
#   <out>/fruitcraft-v<version>-windows.zip   Fruitcraft/ {Fruitcraft.exe, debug.config, engine/, engine-softgl/, data/, docs}
#     engine-softgl/ = engine/ + Mesa llvmpipe opengl32.dll (scripts/fetch-softgl.sh),
#     used by the launcher when the PC has no OpenGL 2.1 driver
#   <out>/fruitcraft-setup-program.exe        the setup program without its package;
#     CI (Windows) replaces the engine icon, re-zips and appends the zip:
#     scripts/make-setup.py -> fruitcraft-v<version>-setup.exe
#   <out>/fruitcraft-v<version>-linux.zip     Fruitcraft/ {Fruitcraft, fruitcraft.py, labels/, game/{engine,data}, docs}
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/dist"
EXE=""
SETUP=""
ONLY=""
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/launcher/windows/Cargo.toml" | head -n1)"

while [ $# -gt 0 ]; do
  case "$1" in
    --exe) EXE="$2"; shift 2 ;;
    --setup) SETUP="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    --version) VERSION="$2"; shift 2 ;;
    --only) ONLY="$2"; shift 2 ;;
    -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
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

if [ "$ONLY" != "linux" ] && [ -z "$EXE" ]; then
  (cd "$ROOT/launcher/windows" && cargo build --release --locked --target x86_64-pc-windows-gnu)
  TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/launcher/windows/target}"
  EXE="$TARGET_DIR/x86_64-pc-windows-gnu/release/Fruitcraft.exe"
fi
if [ "$ONLY" != "linux" ] && [ -z "$SETUP" ]; then
  (cd "$ROOT/installer/windows" && cargo build --release --locked --target x86_64-pc-windows-gnu)
  TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/installer/windows/target}"
  SETUP="$TARGET_DIR/x86_64-pc-windows-gnu/release/fruitcraft-setup.exe"
fi
if [ "$ONLY" != "linux" ]; then
  [ -f "$EXE" ] || { echo "launcher not found: $EXE" >&2; exit 1; }
  [ -f "$SETUP" ] || { echo "setup program not found: $SETUP" >&2; exit 1; }
  "$ROOT/scripts/fetch-softgl.sh" "$ROOT/game/softgl"
fi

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
WZIP="$OUT/fruitcraft-v$VERSION-windows.zip"
LZIP="$OUT/fruitcraft-v$VERSION-linux.zip"
if [ "$ONLY" != "linux" ]; then
W="$STAGE/windows/Fruitcraft"
mkdir -p "$W"
cp "$EXE" "$W/Fruitcraft.exe"
copy_game "$W"
# software OpenGL twin of the engine: Windows loads opengl32.dll from the
# program's own folder first, so only this copy uses Mesa
cp -a "$W/engine" "$W/engine-softgl"
cp "$ROOT/game/softgl/opengl32.dll" "$ROOT/game/softgl/libgallium_wgl.dll" "$ROOT/game/softgl/VERSION" "$W/engine-softgl/"
cp "$ROOT/docs/MESA-LICENSE.txt" "$W/engine-softgl/MESA-LICENSE.txt"
cp "$ROOT/docs/MESA-LICENSE.txt" "$W/"
cp "$ROOT/docs/README-windows.txt" "$W/README.txt"
cp "$ROOT/launcher/debug.config" "$W/debug.config"
cp "$ROOT/LICENSE-Solar2D.txt" "$ROOT/NOTICE.md" "$W/"
cp "$ROOT/launcher/windows/res/fonts/OFL-Vazirmatn.txt" "$W/OFL-Vazirmatn.txt"
rm -f "$WZIP"
(cd "$STAGE/windows" && zip -q -r -9 -X "$WZIP" Fruitcraft)
cp "$SETUP" "$OUT/fruitcraft-setup-program.exe"
fi

# ---------------------------------------------------------------- Linux
if [ "$ONLY" != "windows" ]; then
L="$STAGE/linux/Fruitcraft"
mkdir -p "$L"
cp "$ROOT/launcher/linux/Fruitcraft" "$ROOT/launcher/linux/fruitcraft.py" "$L/"
chmod 755 "$L/Fruitcraft" "$L/fruitcraft.py"
cp -a "$ROOT/launcher/linux/labels" "$L/labels"
copy_game "$L/game"
cp "$ROOT/docs/README-linux.txt" "$L/README.txt"
cp "$ROOT/launcher/debug.config" "$L/game/debug.config"
cp "$ROOT/LICENSE-Solar2D.txt" "$ROOT/NOTICE.md" "$L/"
rm -f "$LZIP"
(cd "$STAGE/linux" && zip -q -r -9 -X "$LZIP" Fruitcraft)
fi

if [ -z "$ONLY" ]; then
  (cd "$OUT" && sha256sum "$(basename "$WZIP")" "$(basename "$LZIP")" > "fruitcraft-v$VERSION-SHA256SUMS.txt")
  cat "$OUT/fruitcraft-v$VERSION-SHA256SUMS.txt"
fi
ls -l "$OUT"
