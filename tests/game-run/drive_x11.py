#!/usr/bin/env python3
"""Drives the game window on an X display (Wine) with the same actions.txt as
run-windows.ps1: "<when>[!<unless scene>] <verb> <args>", <when> = seconds
since the engine window appeared or "@<scene>+<seconds>" (scene/overlay names
from the bootstrap's [scene] log lines).

  drive_x11.py <out dir> <engine log> <seconds> <actions.txt> <launcher window ids>
"""
import os
import re
import subprocess
import sys
import time

out, log_path, total, actions, launcher_ids = sys.argv[1], sys.argv[2], float(sys.argv[3]), sys.argv[4], sys.argv[5]
skip = set(launcher_ids.split())
T0 = time.time()
CW, CH = 512.0, 320.0


def note(msg):
    line = "%5.1fs %s" % (time.time() - T0, msg)
    print(line, flush=True)
    with open(os.path.join(out, "events.txt"), "a", encoding="utf-8") as f:
        f.write(line + "\n")


def xdo(*args):
    return subprocess.run(["xdotool", *args], capture_output=True, text=True).stdout


def shot(name):
    subprocess.run(["import", "-display", os.environ.get("DISPLAY", ":99"), "-window", "root",
                    os.path.join(out, name + ".png")], capture_output=True)


def engine_window():
    for w in xdo("search", "--onlyvisible", "--name", ".").split():
        if w in skip:
            continue
        name = xdo("getwindowname", w).strip()
        if name in ("Fruitcraft", "Corona Shell") or name.startswith("Fruitcraft"):
            return w
    return None


def geometry(w):
    g = {}
    for line in xdo("getwindowgeometry", "--shell", w).splitlines():
        k, _, v = line.partition("=")
        g[k] = int(v) if v.isdigit() else v
    return g


plan = []
if os.path.isfile(actions):
    for line in open(actions, encoding="utf-8"):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        parts = line.split(None, 2)
        when, unless = parts[0], ""
        if "!" in when:
            when, unless = when.split("!", 1)
        scene, at = "", 0.0
        if when.startswith("@"):
            m = re.match(r"^@([^+]+)\+?([0-9.]*)$", when)
            scene, at = m.group(1), float(m.group(2) or 0)
        else:
            at = float(when)
        plan.append(dict(at=at, scene=scene, unless=unless, verb=parts[1],
                         arg=parts[2] if len(parts) > 2 else "", done=False))

seen = {}
engine_t0 = None
next_shot = 0.0
last_windows = None
while time.time() - T0 < total:
    t = time.time() - T0
    w = engine_window()
    if w and engine_t0 is None:
        engine_t0 = t
        note("engine window %s appeared" % w)
    wl = " | ".join("%s %s" % (x, xdo("getwindowname", x).strip())
                    for x in xdo("search", "--onlyvisible", "--name", ".").split())
    if wl != last_windows:
        note("windows: " + wl)
        last_windows = wl
    if os.path.isfile(log_path):
        with open(log_path, encoding="utf-8", errors="replace") as f:
            for line in f:
                if "[scene] " in line:
                    for m in re.finditer(r"(?:scene|overlay)=(\S+)", line):
                        if m.group(1) not in seen:
                            seen[m.group(1)] = t
                            note("scene seen: " + m.group(1))
    if engine_t0 is not None and w:
        rel = t - engine_t0
        for a in plan:
            if a["done"]:
                continue
            if a["unless"] and a["unless"] in seen:
                a["done"] = True
                continue
            if a["scene"]:
                if a["scene"] not in seen or t < seen[a["scene"]] + a["at"]:
                    continue
            elif rel < a["at"]:
                continue
            a["done"] = True
            g = geometry(w)
            X, Y, W, H = g.get("X", 0), g.get("Y", 0), g.get("WIDTH", 1280), g.get("HEIGHT", 800)
            if a["verb"] == "tap":
                cx, cy = (float(v) for v in a["arg"].split())
                s = min(W / CW, H / CH)
                x, y = int(X + (W - CW * s) / 2 + cx * s), int(Y + (H - CH * s) / 2 + cy * s)
                xdo("mousemove", str(x), str(y), "click", "1")
                note("tap %s -> %d,%d (window %dx%d+%d+%d)" % (a["arg"], x, y, W, H, X, Y))
            elif a["verb"] == "click":
                fx, fy = (float(v) for v in a["arg"].split())
                xdo("mousemove", str(int(X + fx * W)), str(int(Y + fy * H)), "click", "1")
                note("click " + a["arg"])
            elif a["verb"] == "key":
                k = {"{ESC}": "Escape", "{ENTER}": "Return"}.get(a["arg"], a["arg"])
                xdo("key", k)
                note("key " + k)
            elif a["verb"] == "shot":
                shot("w-" + a["arg"])
                note("shot " + a["arg"])
                continue
            time.sleep(1.5)
            shot("a%03d-%s" % (int(t), a["verb"]))
    if t >= next_shot:
        shot("w%03d" % int(t))
        next_shot += 10
    time.sleep(0.5)
shot("w-final")
note("driver done")
