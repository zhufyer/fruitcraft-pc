#!/usr/bin/env bash
# Downloads the software OpenGL fallback (Mesa llvmpipe, 32-bit, from
# mesa-dist-win) into game/softgl/. The Solar2D engine is a 32-bit program,
# so the x86 build is the one it can load.
#
#   scripts/fetch-softgl.sh [dest]        (default: game/softgl)
#
# Pinned version + SHA-256; the archive is cached in ${XDG_CACHE_HOME:-~/.cache}.
set -euo pipefail
MESA_VERSION="26.3.2"
MESA_SHA256="c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08"
URL="https://github.com/pal1000/mesa-dist-win/releases/download/$MESA_VERSION/mesa3d-$MESA_VERSION-release-msvc.7z"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="${1:-$ROOT/game/softgl}"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/fruitcraft"
ARCHIVE="$CACHE/mesa3d-$MESA_VERSION-release-msvc.7z"
mkdir -p "$CACHE" "$DEST"

if [ -f "$DEST/opengl32.dll" ] && [ -f "$DEST/libgallium_wgl.dll" ] && grep -qx "$MESA_VERSION" "$DEST/VERSION" 2>/dev/null; then
  echo "softgl: Mesa $MESA_VERSION already in $DEST"
  exit 0
fi
if ! echo "$MESA_SHA256  $ARCHIVE" | sha256sum -c --status 2>/dev/null; then
  echo "softgl: downloading $URL"
  curl -fsSL --retry 3 -o "$ARCHIVE.part" "$URL"
  mv "$ARCHIVE.part" "$ARCHIVE"
  echo "$MESA_SHA256  $ARCHIVE" | sha256sum -c
fi
SEVENZ="$(command -v 7z || command -v 7zz || command -v 7za || true)"
[ -n "$SEVENZ" ] || { echo "softgl: 7z (p7zip / 7zip) is required" >&2; exit 1; }
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
"$SEVENZ" x -y -o"$TMP" "$ARCHIVE" x86/opengl32.dll x86/libgallium_wgl.dll > /dev/null
cp "$TMP/x86/opengl32.dll" "$TMP/x86/libgallium_wgl.dll" "$DEST/"
echo "$MESA_VERSION" > "$DEST/VERSION"
cp "$ROOT/docs/MESA-LICENSE.txt" "$DEST/LICENSE.txt"
echo "softgl: Mesa $MESA_VERSION (x86 llvmpipe) -> $DEST"
ls -l "$DEST"
