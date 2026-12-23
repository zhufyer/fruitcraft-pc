#!/usr/bin/env bash
# Runs the Linux package end to end on a headless Linux box (Xvfb + Wine):
# starts the launcher, presses Enter (profile 1, auto server), waits for the
# launcher to prepare Wine and start the engine, then records screenshots,
# windows and logs while optional scripted clicks drive the game.
#
#   run-wine.sh <unzipped Fruitcraft folder> <out dir> [seconds] [actions.txt]
# actions.txt uses the same format as run-windows.ps1 (click/key/shot).
set -u
APP="$(cd "$1" && pwd)"
OUT="$(mkdir -p "$2" && cd "$2" && pwd)"
SECONDS_TOTAL="${3:-420}"
ACTIONS="${4:-}"
export DISPLAY=:99
EV="$OUT/events.txt"
T0=$(date +%s)
note() { echo "$(( $(date +%s) - T0 ))s $*" | tee -a "$EV"; }
shot() { import -display :99 -window root "$OUT/$1.png" 2>/dev/null || true; }

Xvfb :99 -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
sleep 2
(openbox >/dev/null 2>&1 &) || true
sleep 1

export FRUITCRAFT_DEBUG=1
export WINEDEBUG="${WINEDEBUG:-err+all,fixme-all}"
"$APP/Fruitcraft" > "$OUT/launcher-stdout.txt" 2>&1 &
LPID=$!
note "launcher pid $LPID"
sleep 12
shot "w000-launcher"
# start with the selected profile (Enter = Start in the picker)
WID=$(xdotool search --pid "$LPID" 2>/dev/null | tail -n1)
[ -n "$WID" ] && xdotool windowactivate --sync "$WID" 2>/dev/null
xdotool key Return
note "pressed Enter in the launcher (window ${WID:-?})"

engine_wid() {
  for name in "^Fruitcraft$" "^Corona Shell$" "Fruitcraft"; do
    for w in $(xdotool search --onlyvisible --name "$name" 2>/dev/null); do
      [ "$w" = "$WID" ] && continue
      echo "$w"; return
    done
  done
}

declare -a PLAN=()
if [ -n "$ACTIONS" ] && [ -f "$ACTIONS" ]; then
  while IFS= read -r line; do
    line="${line%%#*}"; [ -z "${line// }" ] && continue
    PLAN+=("$line")
  done < "$ACTIONS"
fi
declare -A DONE=()
ENGINE_T0=""
next=10
last_windows=""
while :; do
  now=$(( $(date +%s) - T0 ))
  [ "$now" -ge "$SECONDS_TOTAL" ] && break
  ew=$(engine_wid)
  if [ -n "$ew" ] && [ -z "$ENGINE_T0" ]; then ENGINE_T0=$now; note "engine window $ew appeared"; fi
  wl=$(xdotool search --onlyvisible --name . 2>/dev/null | while read -r w; do
         printf '%s %s | ' "$w" "$(xdotool getwindowname "$w" 2>/dev/null)"; done)
  if [ "$wl" != "$last_windows" ]; then note "windows: $wl"; last_windows="$wl"; fi
  if [ -n "$ENGINE_T0" ]; then
    rel=$(( now - ENGINE_T0 ))
    for i in "${!PLAN[@]}"; do
      [ -n "${DONE[$i]:-}" ] && continue
      read -r at verb arg1 arg2 <<< "${PLAN[$i]}"
      [ "$rel" -lt "${at%.*}" ] && continue
      DONE[$i]=1
      case "$verb" in
        click)
          eval "$(xdotool getwindowgeometry --shell "$ew" 2>/dev/null)"
          x=$(python3 -c "print(int(${X:-0} + $arg1 * ${WIDTH:-1280}))"); y=$(python3 -c "print(int(${Y:-0} + $arg2 * ${HEIGHT:-800}))")
          xdotool mousemove "$x" "$y" click 1
          note "click $arg1 $arg2 -> $x,$y (window ${WIDTH}x${HEIGHT}+${X}+${Y})" ;;
        tap)
          eval "$(xdotool getwindowgeometry --shell "$ew" 2>/dev/null)"
          read -r x y <<< "$(python3 -c "
w,h=${WIDTH:-1280},${HEIGHT:-800}; s=min(w/512.0,h/320.0)
print(int(${X:-0}+(w-512*s)/2+$arg1*s), int(${Y:-0}+(h-320*s)/2+$arg2*s))")"
          xdotool mousemove "$x" "$y" click 1
          sleep 1.5; shot "$(printf 'a%03d-tap' "$now")"
          note "tap $arg1 $arg2 -> $x,$y (window ${WIDTH}x${HEIGHT}+${X}+${Y})" ;;
        key)
          k="$arg1"; [ "$k" = "{ESC}" ] && k=Escape; [ "$k" = "{ENTER}" ] && k=Return
          xdotool key "$k"; note "key $k" ;;
        shot) shot "w-$arg1"; note "shot $arg1" ;;
      esac
    done
  fi
  if [ "$now" -ge "$next" ]; then shot "$(printf 'w%03d' "$now")"; next=$(( next + 10 )); fi
  sleep 1
done
shot "w-final"
note "stopping"
pkill -f Corona.Shell.exe 2>/dev/null
sleep 3
kill "$LPID" 2>/dev/null
cp "$APP"/*.log "$OUT/" 2>/dev/null
cp "$APP"/*.log.old "$OUT/" 2>/dev/null
for d in "${XDG_STATE_HOME:-$HOME/.local/state}/fruitcraft"; do cp "$d"/*.log "$OUT/" 2>/dev/null; done
note "done"
