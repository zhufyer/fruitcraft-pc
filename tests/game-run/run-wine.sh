#!/usr/bin/env bash
# Runs the Linux package end to end on a headless Linux box (Xvfb + Wine):
# starts the launcher, presses Enter (profile 1, auto server), waits for the
# launcher to prepare Wine and start the engine, then records screenshots,
# windows and logs while drive_x11.py plays the scripted actions.
#
#   run-wine.sh <unzipped Fruitcraft folder> <out dir> [seconds] [actions.txt]
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$(cd "$1" && pwd)"
OUT="$(mkdir -p "$2" && cd "$2" && pwd)"
TOTAL="${3:-420}"
ACTIONS="${4:-}"
export DISPLAY=:99
T0=$(date +%s)
note() { echo "$(( $(date +%s) - T0 ))s $*" | tee -a "$OUT/events.txt"; }

Xvfb :99 -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
sleep 2
openbox >/dev/null 2>&1 &
sleep 1
glxinfo -B > "$OUT/glxinfo.txt" 2>&1 || true

export FRUITCRAFT_DEBUG=1
export WINEDEBUG="${WINEDEBUG:-err+all,fixme-all}"
"$APP/Fruitcraft" > "$OUT/launcher-stdout.txt" 2>&1 &
LPID=$!
note "launcher pid $LPID"
sleep 12
import -display :99 -window root "$OUT/w-launcher.png" 2>/dev/null
LAUNCHER_WINDOWS=$(xdotool search --onlyvisible --name . 2>/dev/null | tr '\n' ' ')
note "launcher windows: $LAUNCHER_WINDOWS"
for w in $LAUNCHER_WINDOWS; do xdotool windowactivate --sync "$w" 2>/dev/null; done
xdotool key Return
note "pressed Enter in the launcher"

python3 "$HERE/drive_x11.py" "$OUT" "$APP/fruitcraft-engine.log" "$TOTAL" "$ACTIONS" "$LAUNCHER_WINDOWS"

note "stopping"
pkill -f Corona.Shell.exe 2>/dev/null
sleep 3
kill "$LPID" 2>/dev/null
cp "$APP"/*.log "$OUT/" 2>/dev/null
cp "$APP"/*.log.old "$OUT/" 2>/dev/null
note "done"
