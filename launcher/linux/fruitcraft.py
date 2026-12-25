#!/usr/bin/env python3
"""Fruitcraft PC - launcher for Linux.

Same picker as the Windows launcher (four profiles, right-to-left Persian UI
drawn with the game's own art, server switch Iran / Auto / Global). The game
itself is the Windows build of the Solar2D runtime, started through Wine with
one Wine prefix per profile.

Needs Python 3.8+, Tkinter and Pillow. Persian text is shaped with Pillow's
libraqm (HarfBuzz) when available; otherwise pre-rendered labels are used.
"""
from __future__ import annotations

import hashlib
import json
import os
import queue
import shutil
import socket
import ssl
import subprocess
import sys
import threading
import time
import tkinter as tk

try:
    from PIL import Image, ImageDraw, ImageFont, ImageTk, features
except ImportError:  # pragma: no cover - checked by the Fruitcraft shell script too
    sys.stderr.write("Pillow is required: sudo apt install python3-pil python3-pil.imagetk\n")
    raise

VERSION = "0.2.3"
APP = "Fruitcraft"

# ----------------------------------------------------------------- paths
HERE = os.path.dirname(os.path.abspath(__file__))
LABELS_DIR = os.path.join(HERE, "labels")


def _find_game_dir() -> str:
    """Package layout: <here>/game. Repository layout: <repo>/game."""
    for cand in (os.path.join(HERE, "game"), os.path.join(HERE, "..", "..", "game")):
        if os.path.isfile(os.path.join(cand, "data", "main.lua")):
            return os.path.abspath(cand)
    return os.path.join(HERE, "game")


GAME = _find_game_dir()
DATA = os.path.join(GAME, "data")
ENGINE_DIR = os.path.join(GAME, "engine")
ENGINE_EXE = os.path.join(ENGINE_DIR, "Corona.Shell.exe")
MAIN_LUA = os.path.join(DATA, "main.lua")

XDG_DATA = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
XDG_CONFIG = os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
XDG_STATE = os.environ.get("XDG_STATE_HOME") or os.path.expanduser("~/.local/state")
PROFILES = os.path.join(XDG_DATA, APP, "profiles")        # same as 0.1.x
SERVER_PREF = os.path.join(XDG_CONFIG, "fruitcraft", "server.txt")  # same as 0.1.13
UPDATE_PREF = os.path.join(XDG_CONFIG, "fruitcraft", "update.txt")  # "off" disables update checks (0.2.2)
PROFILE_COUNT = 4
MAX_NAME = 32

# ----------------------------------------------------------------- texts
TEXTS = {
    "subtitle": "انتخاب پروفایل و شروع بازی",
    "empty": "خالی",
    "start": "شروع",
    "create": "ساخت پروفایل",
    "quit": "خروج",
    "name": "نام:",
    "server": "سرور:",
    "srv_mycountry": "ایران",
    "srv_auto": "خودکار",
    "srv_global": "جهانی",
    "hint": "Enter: شروع    Esc: خروج    چپ و راست: انتخاب پروفایل",
    "probing": "در حال بررسی اتصال به سرور…",
    "preparing": "اولین اجرای این پروفایل: آماده‌سازی Wine (۱ تا ۳ دقیقه)…",
    "starting": "در حال اجرای بازی…",
    "ended": "بازی بسته شد. برای بازی دوباره «شروع» را بزن.",
    "ok": "باشه",
    "run_anyway": "اجرا",
    "back": "بازگشت",
    "unreachable": "سرور بازی جواب نداد.\n"
                   "بدون اتصال به سرور، بازی در صفحهٔ بارگذاری می‌ماند.\n"
                   "اگر در ایران هستی «ایران» و اگر خارج از ایران\n"
                   "یا با فیلترشکن هستی «جهانی» را انتخاب کن.\n"
                   "باز هم اجرا شود؟",
    "all_exist": "هر چهار پروفایل ساخته شده‌اند.\n"
                 "یکی را انتخاب کن؛ برای تغییر نام، نام تازه را\n"
                 "بنویس و «شروع» را بزن.",
    "no_wine": "Wine پیدا نشد.\n"
               "نصب کن:  sudo apt install wine\n"
               "و دوباره لانچر را اجرا کن.",
    "broken": "فایل‌های بازی کامل نیستند.\n"
              "فایل zip را در یک پوشهٔ خالی استخراج کن.",
    "crashed": "بازی غیرمنتظره بسته شد.\n"
               "فایل‌های fruitcraft.log و fruitcraft-engine.log\n"
               "را برای پشتیبانی بفرست.",
    "start_failed": "موتور بازی اجرا نشد.\n"
                    "جزئیات در fruitcraft.log است.",
}
PERSIAN_DIGITS = "۰۱۲۳۴۵۶۷۸۹"


def fa_digits(n: int) -> str:
    return "".join(PERSIAN_DIGITS[int(c)] for c in str(n))


def profile_title(n: int) -> str:
    return "پروفایل " + fa_digits(n)


# ----------------------------------------------------------------- logging
def _pick_log_dir() -> str:
    for d in (HERE, os.path.join(XDG_STATE, "fruitcraft")):
        try:
            os.makedirs(d, exist_ok=True)
            probe = os.path.join(d, ".fruitcraft-write-test-%d" % os.getpid())
            with open(probe, "w"):
                pass
            os.remove(probe)
            return d
        except OSError:
            continue
    return HERE


LOG_DIR = _pick_log_dir()
LOG = os.path.join(LOG_DIR, "fruitcraft.log")
_log_lock = threading.Lock()


def log(msg: str) -> None:
    line = "%s %s" % (time.strftime("%Y-%m-%d %H:%M:%S"), msg)
    with _log_lock:
        try:
            if os.path.exists(LOG) and os.path.getsize(LOG) > 1024 * 1024:
                os.replace(LOG, LOG + ".old")
            with open(LOG, "a", encoding="utf-8") as fh:
                fh.write(line + "\n")
        except OSError:
            pass
    print(line, flush=True)


# ----------------------------------------------------------------- settings
def _read(path: str) -> str | None:
    try:
        with open(path, encoding="utf-8-sig") as fh:
            return fh.read().strip()
    except (OSError, UnicodeDecodeError):
        return None


def _write(path: str, text: str) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as fh:
        fh.write(text)
    os.replace(tmp, path)


def clean_name(s: str) -> str:
    s = "".join(" " if (ord(c) < 32 or ord(c) == 127) else c for c in s).strip()
    return s[:MAX_NAME].strip()


def parse_server(s: str | None) -> str:
    s = (s or "").strip().lower()
    return {"mycountry": "mycountry", "iran": "mycountry", "0": "mycountry",
            "auto": "auto", "1": "auto", "global": "global", "2": "global"}.get(s, "auto")


class Settings:
    def __init__(self, profiles_dir: str = PROFILES, server_pref: str = SERVER_PREF):
        self.profiles_dir = profiles_dir
        self.server_pref = server_pref
        last = _read(os.path.join(profiles_dir, "last.txt"))
        self.selected = int(last) if last and last.isdigit() and 1 <= int(last) <= PROFILE_COUNT else 1
        self.server = parse_server(_read(server_pref))
        self.names: dict[int, str | None] = {}
        for n in range(1, PROFILE_COUNT + 1):
            raw = _read(self.profile_file(n))
            self.names[n] = None if raw is None else clean_name(raw)

    def profile_dir(self, n: int) -> str:
        return os.path.join(self.profiles_dir, "p%d" % n)

    def profile_file(self, n: int) -> str:
        return os.path.join(self.profile_dir(n), "profile.txt")

    def is_created(self, n: int) -> bool:
        return self.names.get(n) is not None

    def display_name(self, n: int) -> str | None:
        return self.names.get(n) or None

    def first_free(self) -> int | None:
        return next((n for n in range(1, PROFILE_COUNT + 1) if not self.is_created(n)), None)

    def save_profile(self, n: int, name: str) -> None:
        name = clean_name(name)
        _write(self.profile_file(n), name)
        self.names[n] = name

    def save_selected(self, n: int) -> None:
        self.selected = n
        _write(os.path.join(self.profiles_dir, "last.txt"), str(n))

    def save_server(self, choice: str) -> None:
        self.server = choice
        _write(self.server_pref, choice)


# ----------------------------------------------------------------- server
HOSTS = {"mycountry": "iran.fruitcraft.ir", "global": "global.fruitcraft.co"}


def https_reachable(host: str, timeout: float = 5.0) -> bool:
    """A TLS handshake with the host succeeds (any certificate)."""
    started = time.time()
    ok = False
    try:
        ctx = ssl.create_default_context()
        ctx.check_hostname = False
        ctx.verify_mode = ssl.CERT_NONE
        with socket.create_connection((host, 443), timeout=timeout) as raw:
            with ctx.wrap_socket(raw, server_hostname=host):
                ok = True
    except (OSError, ssl.SSLError) as exc:
        log("probe %s: %s" % (host, exc))
    log("probe https://%s/ -> %s in %d ms" % (host, "reachable" if ok else "NO ANSWER",
                                               (time.time() - started) * 1000))
    return ok


def clock_in_iran() -> bool:
    """The PC clock is on Iran time (UTC+03:30), what the game itself checks."""
    offset = -(time.altzone if time.daylight and time.localtime().tm_isdst else time.timezone)
    return offset == 12600


def resolve_server(choice: str, in_iran: bool, probe) -> tuple[str, bool]:
    """Returns (server, reachable). Mirrors launcher/windows/src/server.rs."""
    if choice in HOSTS:
        return choice, probe(choice)
    preferred = "mycountry" if in_iran else "global"
    other = "global" if preferred == "mycountry" else "mycountry"
    if probe(preferred):
        return preferred, True
    if probe(other):
        return other, True
    return preferred, False


# ----------------------------------------------------------------- wine
# ----------------------------------------------------------------- auto-update
# Same manifest as the Windows launcher (served by the project website). On
# Linux the launcher tells about a newer version and downloads the Linux zip
# (verified by SHA-256) into ~/Downloads; installing is unzipping it.
MANIFEST_URL = "https://dev.staffwind.ir/fruitcraft-pc/latest.json"
GITHUB_RELEASES = "https://github.com/zhufyer/fruitcraft-pc/releases/download"


def version_parts(v: str) -> list:
    v = (v or "").strip().lstrip("vV")
    for sep in "-+ ":
        v = v.split(sep)[0]
    out = []
    for p in v.split("."):
        digits = ""
        for c in p:
            if not c.isdigit():
                break
            digits += c
        out.append(int(digits) if digits else 0)
    return out


def is_newer(candidate: str, current: str) -> bool:
    a, b = version_parts(candidate), version_parts(current)
    n = max(len(a), len(b))
    return a + [0] * (n - len(a)) > b + [0] * (n - len(b))


def _url_ok(u) -> bool:
    return isinstance(u, str) and (u.startswith("https://") or u.startswith("http://127.0.0.1")
                                   or u.startswith("http://localhost"))


def parse_manifest(text: str) -> dict | None:
    """The manifest's version, notes and Linux download, or None when unusable."""
    try:
        m = json.loads(text)
    except ValueError:
        return None
    if not isinstance(m, dict):
        return None
    version = str(m.get("version") or "").strip().lstrip("vV")
    if not any(version_parts(version)):
        return None
    lin = m.get("linux") if isinstance(m.get("linux"), dict) else {}
    url, sha, size = lin.get("zip_url"), str(lin.get("sha256") or "").lower(), lin.get("size")
    asset = None
    if _url_ok(url) and len(sha) == 64 and all(c in "0123456789abcdef" for c in sha) \
            and isinstance(size, int) and size > 0:
        name = url.split("?")[0].rstrip("/").rsplit("/", 1)[-1] or "fruitcraft-linux.zip"
        urls = [url]
        fb = lin.get("zip_fallback_url")
        fb = fb if _url_ok(fb) else "%s/v%s/%s" % (GITHUB_RELEASES, version, name)
        if fb != url:
            urls.append(fb)
        asset = {"urls": urls, "sha256": sha, "size": size, "name": name}
    return {"version": version, "notes": str(m.get("notes_fa") or ""), "linux": asset}


def manifest_url() -> str | None:
    env = os.environ.get("FRUITCRAFT_UPDATE_URL", "").strip()
    if env.lower() in ("off", "0"):
        return None
    return env or MANIFEST_URL


def update_enabled(path: str) -> bool:
    return (_read(path) or "auto").strip().lower() not in ("off", "0", "no", "false")


def fetch_manifest(url: str, timeout: float = 8.0) -> dict | None:
    import urllib.request
    req = urllib.request.Request(url, headers={"User-Agent": "FruitcraftPC-Linux/" + VERSION,
                                               "Cache-Control": "no-cache"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return parse_manifest(r.read(256 * 1024).decode("utf-8"))


def download_verified(asset: dict, dest_dir: str, progress=None) -> str:
    """Downloads the asset (mirror first, then GitHub) and checks size + SHA-256."""
    import urllib.request
    os.makedirs(dest_dir, exist_ok=True)
    dest = os.path.join(dest_dir, asset["name"])
    part = dest + ".part"
    last = "no download URL"
    for i, url in enumerate(asset["urls"]):
        try:
            h = hashlib.sha256()
            done = 0
            req = urllib.request.Request(url, headers={"User-Agent": "FruitcraftPC-Linux/" + VERSION})
            with urllib.request.urlopen(req, timeout=20) as r, open(part, "wb") as f:
                while True:
                    chunk = r.read(256 * 1024)
                    if not chunk:
                        break
                    done += len(chunk)
                    if done > asset["size"]:
                        raise OSError("more data than announced")
                    h.update(chunk)
                    f.write(chunk)
                    if progress:
                        progress(done, asset["size"], i)
            if done != asset["size"]:
                raise OSError("got %d of %d bytes" % (done, asset["size"]))
            if h.hexdigest() != asset["sha256"]:
                raise OSError("SHA-256 mismatch")
            os.replace(part, dest)
            log("update: %s verified (%d bytes)" % (dest, done))
            return dest
        except Exception as exc:  # noqa: BLE001 - any failure moves on to the next mirror
            last = "%s: %s" % (url, exc)
            log("update: " + last)
            try:
                os.remove(part)
            except OSError:
                pass
    raise OSError(last)


def find_wine() -> str | None:
    for name in ("wine", "wine64", "wine-stable", "wine-development"):
        p = shutil.which(name)
        if p:
            return p
    for p in ("/opt/wine-stable/bin/wine", "/opt/wine-staging/bin/wine", "/usr/lib/wine/wine64"):
        if os.access(p, os.X_OK):
            return p
    return None


def win_path(p: str) -> str:
    """POSIX path -> Wine Z: path."""
    return "Z:" + os.path.abspath(p).replace("/", "\\")


def install_problems() -> list[str]:
    missing = [p for p in (MAIN_LUA, os.path.join(DATA, "main.lu"), ENGINE_EXE,
                           os.path.join(ENGINE_DIR, "CoronaLabs.Corona.Native.dll"))
               if not os.path.isfile(p)]
    try:
        modules = sum(1 for f in os.listdir(DATA) if f.endswith(".lu"))
    except OSError:
        modules = 0
    if modules < 300:
        missing.append("%s (%d .lu)" % (DATA, modules))
    return missing


# ----------------------------------------------------------------- text rendering
FONT_TITLE = os.path.join(DATA, "QuadonSoltanBold.ttf")
FONT_BODY = os.path.join(DATA, "fonts", "Vazir-Regular.ttf")
RAQM = features.check("raqm")


def _font(path: str, size: int):
    try:
        return ImageFont.truetype(path, size)
    except OSError:
        return ImageFont.load_default()


def render_text(text: str, font_path: str, size: int, rgb: tuple) -> Image.Image:
    """Shaped right-to-left text as a transparent image (needs libraqm)."""
    font = _font(font_path, size)
    kw = {"direction": "rtl", "language": "fa"} if RAQM else {}
    box = font.getbbox(text, **kw)
    pad = 4
    w, h = max(1, box[2] - box[0]) + 2 * pad, max(1, box[3] - box[1]) + 2 * pad
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(im).text((pad - box[0], pad - box[1]), text, font=font, fill=rgb + (255,), **kw)
    return im


def label_key(text: str, font_path: str, size: int, rgb: tuple) -> str:
    """File name of a pre-rendered label (shared with tools/make_labels.py)."""
    import hashlib
    digest = hashlib.sha1(("%s|%s|%d|%s" % (text, os.path.basename(font_path), size, rgb)).encode("utf-8"))
    return digest.hexdigest()[:16] + ".png"


class TextRenderer:
    """libraqm when available, else pre-rendered labels, else None."""

    def __init__(self):
        self.cache: dict = {}
        log("text shaping: %s" % ("libraqm (HarfBuzz)" if RAQM else "pre-rendered labels"))

    def get(self, text: str, font_path: str, size: int, rgb: tuple):
        key = (text, font_path, size, rgb)
        if key in self.cache:
            return self.cache[key]
        img = None
        if RAQM:
            img = render_text(text, font_path, size, rgb)
        else:
            p = os.path.join(LABELS_DIR, label_key(text, font_path, size, rgb))
            if os.path.isfile(p):
                img = Image.open(p).convert("RGBA")
        self.cache[key] = img
        return img


# ----------------------------------------------------------------- layout (= layout.rs)
W, H = 720, 492
MARGIN = 36
CARD_W, CARD_H, CARD_Y = 150, 142, 146
CARD_GAP = (W - 2 * MARGIN - 4 * CARD_W) // 3
BTN_W, BTN_H, BTN_Y = 200, 54, 304
BTN_GAP = (W - 2 * MARGIN - 3 * BTN_W) // 2
ROW_LABEL_W, ROW_GAP, ROW_CONTROL_W = 64, 12, 330
ROW_X = (W - ROW_LABEL_W - ROW_GAP - ROW_CONTROL_W) // 2
NAME_Y, NAME_H, SERVER_Y, SERVER_H = 376, 30, 418, 32
PILL_GAP = 12
PILL_W = (ROW_CONTROL_W - 2 * PILL_GAP) // 3
SERVERS = ("mycountry", "auto", "global")  # right to left


def card_rect(n):
    return (W - MARGIN - CARD_W - (n - 1) * (CARD_W + CARD_GAP), CARD_Y, CARD_W, CARD_H)


def button_rect(name):
    slot = {"start": 0, "create": 1, "quit": 2}[name]
    return (W - MARGIN - BTN_W - slot * (BTN_W + BTN_GAP), BTN_Y, BTN_W, BTN_H)


def pill_rect(choice):
    slot = SERVERS.index(choice)
    return (ROW_X + ROW_CONTROL_W - PILL_W - slot * (PILL_W + PILL_GAP), SERVER_Y, PILL_W, SERVER_H)


NAME_EDIT = (ROW_X, NAME_Y, ROW_CONTROL_W, NAME_H)
NAME_LABEL = (ROW_X + ROW_CONTROL_W + ROW_GAP, NAME_Y, ROW_LABEL_W, NAME_H)
SERVER_LABEL = (ROW_X + ROW_CONTROL_W + ROW_GAP, SERVER_Y, ROW_LABEL_W, SERVER_H)
STATUS = (0, 458, W, 28)


def hit_test(x, y):
    def inside(r):
        return r[0] <= x < r[0] + r[2] and r[1] <= y < r[1] + r[3]
    for n in range(1, PROFILE_COUNT + 1):
        if inside(card_rect(n)):
            return ("card", n)
    for b in ("start", "create", "quit"):
        if inside(button_rect(b)):
            return (b, None)
    for s in SERVERS:
        if inside(pill_rect(s)):
            return ("server", s)
    return None


def next_profile(cur: int, left_arrow: bool) -> int:
    """RTL row: Left goes to the next profile (further left on screen)."""
    return cur % PROFILE_COUNT + 1 if left_arrow else (cur - 2) % PROFILE_COUNT + 1


# ----------------------------------------------------------------- drawing helpers
def rgb(hexv: int) -> tuple:
    return ((hexv >> 16) & 255, (hexv >> 8) & 255, hexv & 255)


def round_rect(img, r, radius, fill, alpha=255, outline=None, width=0, outline_alpha=255):
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    x, y, w, h = r
    d.rounded_rectangle((x, y, x + w - 1, y + h - 1), radius=radius, fill=rgb(fill) + (alpha,))
    if outline is not None and width:
        d.rounded_rectangle((x, y, x + w - 1, y + h - 1), radius=radius,
                            outline=rgb(outline) + (outline_alpha,), width=width)
    img.alpha_composite(layer)


def build_background() -> Image.Image:
    splash = os.path.join(DATA, "Assets-SD", "Splash")
    bg = Image.new("RGBA", (W, H), rgb(0x16212B) + (255,))
    for name in ("FC-SplashBackground@2x.png", "FC-SplashBackground.png"):
        p = os.path.join(splash, name)
        if os.path.isfile(p):
            src = Image.open(p).convert("RGBA")
            scale = max(W / src.width, H / src.height)
            src = src.resize((max(W, round(src.width * scale)), max(H, round(src.height * scale))), Image.LANCZOS)
            left, top = (src.width - W) // 2, (src.height - H) // 2
            bg = src.crop((left, top, left + W, top + H))
            bg = Image.alpha_composite(bg, Image.new("RGBA", (W, H), (0, 0, 0, 115)))
            break
    for name in ("Fruit-Craft-F@2x.png", "Fruit-Craft-F.png", "Fruit-Craft-E@2x.png"):
        p = os.path.join(splash, name)
        if os.path.isfile(p):
            logo = Image.open(p).convert("RGBA")
            logo = logo.resize((round(logo.width * 92 / logo.height), 92), Image.LANCZOS)
            bg.alpha_composite(logo, ((W - logo.width) // 2, 10))
            break
    return bg


def fixed_label_specs() -> list:
    """Every fixed (text, font, size, colour) the UI draws; tools/make_labels.py
    pre-renders these for systems whose Pillow lacks libraqm. Keep in sync
    with Launcher.redraw() and Launcher.dialog()."""
    white, gold, muted, dark, status = (255, 255, 255), (242, 210, 74), (154, 168, 180), (32, 48, 74), (208, 216, 224)
    specs = [(TEXTS["subtitle"], FONT_BODY, 22, white), (TEXTS["empty"], FONT_BODY, 21, muted),
             (TEXTS["name"], FONT_BODY, 21, white), (TEXTS["server"], FONT_BODY, 21, white)]
    for n in range(1, PROFILE_COUNT + 1):
        specs += [(profile_title(n), FONT_TITLE, 26, gold), (profile_title(n), FONT_BODY, 21, white)]
    for b in ("start", "create", "quit"):
        specs.append((TEXTS[b], FONT_TITLE, 30, white))
    for c in SERVERS:
        specs += [(TEXTS["srv_" + c], FONT_BODY, 17, white), (TEXTS["srv_" + c], FONT_BODY, 17, dark)]
    for k in ("hint", "probing", "preparing", "starting", "ended"):
        specs.append((TEXTS[k], FONT_BODY, 16, status))
    for k in ("unreachable", "all_exist", "no_wine", "broken", "crashed", "start_failed"):
        specs += [(line, FONT_BODY, 19, white) for line in TEXTS[k].split("\n") if line]
    for k in ("ok", "run_anyway", "back"):
        specs.append((TEXTS[k], FONT_TITLE, 24, white))
    return specs


# ----------------------------------------------------------------- the window
class Launcher(tk.Tk):
    def __init__(self, settings: Settings):
        super().__init__(className="Fruitcraft")
        self.settings = settings
        self.title(APP)
        self.resizable(False, False)
        self.phase = "idle"          # idle | busy | playing
        self.hover = None
        self.pressed = None
        self.status = TEXTS["hint"]
        self.events: queue.Queue = queue.Queue()
        self.text = TextRenderer()
        self.background = build_background()
        self._photo = None

        self.canvas = tk.Canvas(self, width=W, height=H, highlightthickness=0, bd=0)
        self.canvas.pack()
        self._image_item = self.canvas.create_image(0, 0, anchor="nw")
        x, y, w, h = NAME_EDIT
        self.name_var = tk.StringVar(value=settings.display_name(settings.selected) or "")
        self.entry = tk.Entry(self, textvariable=self.name_var, justify="right", relief="flat",
                              bd=0, highlightthickness=0, bg="#ffffff", fg="#101820",
                              insertbackground="#101820", font=("Vazirmatn", 13))
        self.entry.place(x=x + 10, y=y + 4, width=w - 20, height=h - 8)

        self.canvas.bind("<Motion>", self._on_motion)
        self.canvas.bind("<Leave>", lambda e: self._set_hover(None))
        self.canvas.bind("<ButtonPress-1>", self._on_press)
        self.canvas.bind("<ButtonRelease-1>", self._on_release)
        self.bind("<Return>", lambda e: self.action(("start", None)))
        self.bind("<KP_Enter>", lambda e: self.action(("start", None)))
        self.bind("<Escape>", lambda e: self.action(("quit", None)))
        self.bind("<Left>", lambda e: self._arrow(True, e))
        self.bind("<Right>", lambda e: self._arrow(False, e))
        self.protocol("WM_DELETE_WINDOW", lambda: self.action(("quit", None)))
        self._center()
        self.redraw()
        self.after(100, self._pump)
        log("picker shown")
        self.update_info = None
        if update_enabled(UPDATE_PREF) and manifest_url():
            self.after(1200, self.check_update)
        else:
            log("update: automatic check off")

    # -- geometry --------------------------------------------------------
    def _center(self):
        self.update_idletasks()
        sw, sh = self.winfo_screenwidth(), self.winfo_screenheight()
        self.geometry("%dx%d+%d+%d" % (W, H, max(0, (sw - W) // 2), max(0, (sh - H) // 2)))

    # -- drawing ---------------------------------------------------------
    def _put_text(self, img, text, font, size, color, rect, align="center"):
        lab = self.text.get(text, font, size, color)
        x, y, w, h = rect
        if lab is None:  # no shaping available: Tk draws it (may look unjoined)
            anchor = {"center": "center", "right": "e"}[align]
            tx = x + w // 2 if align == "center" else x + w
            self.canvas.create_text(tx, y + h // 2, text=text, anchor=anchor, tags="fallback",
                                    fill="#%02x%02x%02x" % color, font=("DejaVu Sans", max(8, size - 6)))
            return
        if lab.width > w:
            lab = lab.crop((lab.width - w, 0, lab.width, lab.height))
        px = x + (w - lab.width) // 2 if align == "center" else x + w - lab.width
        img.alpha_composite(lab, (px, y + (h - lab.height) // 2))

    def redraw(self):
        self.canvas.delete("fallback")
        s = self.settings
        busy = self.phase != "idle"
        img = self.background.copy()
        white, gold, muted = (255, 255, 255), (242, 210, 74), (154, 168, 180)
        self._put_text(img, TEXTS["subtitle"], FONT_BODY, 22, white, (0, 104, W, 34))
        for n in range(1, PROFILE_COUNT + 1):
            r = card_rect(n)
            sel = s.selected == n
            hov = self.hover == ("card", n) and not busy
            fill, alpha = (0x2A4A6A, 235) if sel else (0x26425E, 225) if hov else (0x1E2C3A, 205)
            outline, width = (0xFFD24A, 3) if sel else (0xD8E4F0, 2) if hov else (0x6E7C8A, 1)
            round_rect(img, r, 18, fill, alpha, outline, width)
            av = (r[0] + r[2] // 2 - 22, r[1] + 46, 44, 44)
            round_rect(img, av, 22, 0x3D7EBF if s.is_created(n) else 0x4A5A68)
            self._put_text(img, profile_title(n), FONT_TITLE, 26, gold, (r[0], r[1] + 8, r[2], 34))
            name = s.display_name(n)
            if name:
                self._put_text(img, name[0], FONT_BODY, 22, white, av)
                self._put_text(img, name, FONT_BODY, 21, white, (r[0] + 8, r[1] + 98, r[2] - 16, 32))
            elif s.is_created(n):
                self._put_text(img, profile_title(n), FONT_BODY, 21, white, (r[0] + 8, r[1] + 98, r[2] - 16, 32))
            else:
                self._put_text(img, TEXTS["empty"], FONT_BODY, 21, muted, (r[0] + 8, r[1] + 98, r[2] - 16, 32))
        for name, base, hot in (("start", 0x2FA84F, 0x39C05C), ("create", 0x2E86C1, 0x3D9BD6),
                                ("quit", 0xC0392B, 0xD94A3A)):
            r = button_rect(name)
            active = not busy and self.hover == (name, None)
            alpha = 110 if busy and name != "quit" else 255
            round_rect(img, r, 16, hot if active else base, alpha)
            round_rect(img, (r[0] + 3, r[1] + 3, r[2] - 6, r[3] // 2 - 3), 13, 0xFFFFFF, 30)
            dy = 1 if self.pressed == (name, None) else 0
            self._put_text(img, TEXTS[name], FONT_TITLE, 30, white, (r[0], r[1] + dy, r[2], r[3]))
        round_rect(img, NAME_EDIT, 10, 0xFFFFFF)
        self._put_text(img, TEXTS["name"], FONT_BODY, 21, white, NAME_LABEL, "right")
        self._put_text(img, TEXTS["server"], FONT_BODY, 21, white, SERVER_LABEL, "right")
        for choice in SERVERS:
            r = pill_rect(choice)
            on = s.server == choice
            hov = self.hover == ("server", choice) and not busy
            round_rect(img, r, SERVER_H // 2, 0x2F6FD0 if on else 0xFFFFFF if hov else 0xE8EEF7,
                       255 if on else 235)
            self._put_text(img, TEXTS["srv_" + choice], FONT_BODY, 17,
                           white if on else (32, 48, 74), r)
        self._put_text(img, self.status, FONT_BODY, 16, (208, 216, 224), STATUS)
        self._photo = ImageTk.PhotoImage(img)
        self.canvas.itemconfigure(self._image_item, image=self._photo)
        self.canvas.tag_raise("fallback")

    # -- input -----------------------------------------------------------
    def _set_hover(self, hit):
        if hit != self.hover:
            self.hover = hit
            self.canvas.configure(cursor="hand2" if hit and self.phase == "idle" else "")
            self.redraw()

    def _on_motion(self, e):
        self._set_hover(hit_test(e.x, e.y))

    def _on_press(self, e):
        if self.focus_get() is None:
            self.focus_force()
        self.pressed = hit_test(e.x, e.y)
        if self.pressed:
            self.redraw()

    def _on_release(self, e):
        hit, pressed = hit_test(e.x, e.y), self.pressed
        self.pressed = None
        if hit and hit == pressed:
            self.action(hit)
        else:
            self.redraw()

    def _arrow(self, left, event):
        if event.widget is self.entry or self.phase != "idle":
            return
        self.action(("card", next_profile(self.settings.selected, left)))

    def typed_name(self) -> str:
        return clean_name(self.name_var.get())

    def commit_typed_name(self):
        n, typed = self.settings.selected, self.typed_name()
        if self.settings.is_created(n) and typed and typed != self.settings.display_name(n):
            self.settings.save_profile(n, typed)

    def select(self, n):
        self.settings.save_selected(n)
        self.name_var.set(self.settings.display_name(n) or "")

    def action(self, hit):
        kind, arg = hit
        if self.phase != "idle" and kind != "quit":
            return
        log("action %s %s" % (kind, arg if arg is not None else ""))
        try:
            if kind == "card":
                self.commit_typed_name()
                self.select(arg)
            elif kind == "server":
                self.settings.save_server(arg)
            elif kind == "create":
                n = self.settings.first_free()
                if n is None:
                    self.dialog(TEXTS["all_exist"], [TEXTS["ok"]])
                    return
                name = self.typed_name()
                if not name or name == self.settings.display_name(self.settings.selected):
                    name = profile_title(n)
                self.settings.save_profile(n, name)
                self.select(n)
                self.entry.focus_set()
            elif kind == "start":
                self.start()
                return
            elif kind == "quit":
                if self.phase == "playing":
                    return
                self.commit_typed_name()
                log("launcher exit")
                self.destroy()
                return
        except OSError as exc:
            log("ERROR saving settings: %s" % exc)
        self.redraw()

    # -- dialogs (Persian text shaped like the rest of the UI) -----------
    def dialog(self, text: str, buttons: list) -> int:
        top = tk.Toplevel(self)
        top.title(APP)
        top.transient(self)
        top.resizable(False, False)
        top.configure(bg="#1e2c3a")
        result = {"i": len(buttons) - 1}
        lines = []
        for line in text.split("\n"):
            lab = self.text.get(line, FONT_BODY, 19, (255, 255, 255)) if line else None
            lines.append((line, lab))
        width = max([380] + [lab.width + 40 for _, lab in lines if lab is not None])
        height = sum((lab.height if lab is not None else 14) for _, lab in lines) + 40
        body = Image.new("RGBA", (width, height), rgb(0x1E2C3A) + (255,))
        y = 20
        fallback = []
        for line, lab in lines:
            if lab is not None:
                body.alpha_composite(lab, (width - 20 - lab.width, y))
                y += lab.height
            else:
                if line:
                    fallback.append((y, line))
                y += 14 if not line else 26
        photo = ImageTk.PhotoImage(body)
        c = tk.Canvas(top, width=width, height=height, highlightthickness=0, bd=0, bg="#1e2c3a")
        c.create_image(0, 0, anchor="nw", image=photo)
        for fy, line in fallback:
            c.create_text(width - 20, fy, text=line, anchor="ne", fill="white")
        c.image = photo
        c.pack()
        row = tk.Frame(top, bg="#1e2c3a")
        row.pack(pady=(0, 16))
        refs = []
        for i, label in reversed(list(enumerate(buttons))):  # first button right-most
            img = self.text.get(label, FONT_TITLE, 24, (255, 255, 255))
            ph = ImageTk.PhotoImage(img) if img is not None else None
            refs.append(ph)
            b = tk.Button(row, image=ph, text=label if ph is None else "", relief="flat",
                          bg="#2fa84f" if i == 0 else "#5a6b7b", activebackground="#39c05c",
                          padx=18, pady=4, command=lambda i=i: (result.update(i=i), top.destroy()))
            b.pack(side="left", padx=8)
        top.bind("<Return>", lambda e: (result.update(i=0), top.destroy()))
        top.bind("<Escape>", lambda e: top.destroy())
        top.image_refs = refs
        top.update_idletasks()
        x = self.winfo_rootx() + (W - top.winfo_width()) // 2
        y = self.winfo_rooty() + (H - top.winfo_height()) // 2
        top.geometry("+%d+%d" % (max(0, x), max(0, y)))
        if not self.winfo_viewable():
            top.transient(None)
        top.grab_set()
        top.focus_set()
        self.wait_window(top)
        if self.winfo_viewable():
            self.focus_force()
        return result["i"]

    # -- start / supervise -----------------------------------------------
    def set_status(self, key_or_text):
        self.status = TEXTS.get(key_or_text, key_or_text)
        self.redraw()

    def start(self):
        s = self.settings
        n = s.selected
        name = self.typed_name() or s.display_name(n) or profile_title(n)
        try:
            if not s.is_created(n) or s.display_name(n) != name:
                s.save_profile(n, name)
            s.save_selected(n)
        except OSError as exc:
            log("ERROR saving profile: %s" % exc)
        self.name_var.set(name)
        problems = install_problems()
        if problems:
            log("installation incomplete: %s" % "; ".join(problems))
            self.dialog(TEXTS["broken"], [TEXTS["ok"]])
            return
        wine = find_wine()
        if not wine:
            log("wine not found")
            self.dialog(TEXTS["no_wine"], [TEXTS["ok"]])
            return
        self.phase = "busy"
        self.entry.configure(state="disabled")
        self.set_status("probing")
        choice = s.server
        log("start: profile %d, server choice %s" % (n, choice))

        def work():
            in_iran = clock_in_iran()
            if choice == "auto":
                results = {}
                threads = [threading.Thread(target=lambda k=k: results.__setitem__(k, https_reachable(HOSTS[k])))
                           for k in HOSTS]
                for t in threads:
                    t.start()
                for t in threads:
                    t.join()
                server, ok = resolve_server(choice, in_iran, lambda k: results.get(k, False))
            else:
                server, ok = resolve_server(choice, in_iran, lambda k: https_reachable(HOSTS[k]))
            log("server: %s reachable=%s (clock in Iran: %s)" % (server, ok, in_iran))
            self.events.put(("probed", (server, ok, wine)))

        threading.Thread(target=work, daemon=True).start()

    def _pump(self):
        try:
            while True:
                kind, payload = self.events.get_nowait()
                getattr(self, "_on_" + kind)(payload)
        except queue.Empty:
            pass
        try:
            self.after(150, self._pump)
        except tk.TclError:
            pass  # window destroyed

    # -- auto-update -----------------------------------------------------
    def check_update(self):
        url = manifest_url()
        log("update: checking %s" % url)

        def work():
            try:
                m = fetch_manifest(url)
            except Exception as exc:  # noqa: BLE001
                log("update: check failed: %s" % exc)
                return
            self.events.put(("update_checked", m))

        threading.Thread(target=work, daemon=True).start()

    def _on_update_checked(self, m):
        if not m or not is_newer(m["version"], VERSION) or not m["linux"]:
            log("update: up to date (latest %s, current %s)" % (m and m["version"], VERSION))
            return
        log("update: version %s available" % m["version"])
        self.update_info = m
        if self.phase != "idle":
            return
        notes = [ln.strip() for ln in m["notes"].splitlines() if ln.strip()][:5]
        text = "نسخهٔ %s فروت‌کرفت آماده است.\n%s\nفایل zip لینوکس دانلود و بررسی شود؟" % (
            m["version"], "\n".join("• " + ln.lstrip("-*• ") for ln in notes))
        if self.dialog(text, ["دانلود", "بعداً"]) != 0:
            self.set_status("نسخهٔ %s آماده است." % m["version"])
            return
        asset = m["linux"]
        dest_dir = os.path.join(os.path.expanduser("~"), "Downloads")

        def work():
            try:
                last = [-1]

                def prog(done, total, mirror):
                    pct = done * 100 // max(total, 1)
                    if pct != last[0]:
                        last[0] = pct
                        self.events.put(("update_progress", (pct, mirror)))
                path = download_verified(asset, dest_dir, prog)
                self.events.put(("update_done", (True, path)))
            except Exception as exc:  # noqa: BLE001
                self.events.put(("update_done", (False, str(exc))))

        threading.Thread(target=work, daemon=True).start()

    def _on_update_progress(self, payload):
        pct, mirror = payload
        self.set_status("دانلود نسخهٔ تازه از %s: %d٪" % ("سایت" if mirror == 0 else "گیت‌هاب", pct))

    def _on_update_done(self, payload):
        ok, detail = payload
        if ok:
            self.set_status("نسخهٔ تازه دانلود شد.")
            self.dialog("نسخهٔ تازه دانلود و بررسی شد:\n%s\nآن را در یک پوشهٔ خالی استخراج کن." % detail,
                        [TEXTS["ok"]])
            try:
                subprocess.Popen(["xdg-open", os.path.dirname(detail)], stdout=subprocess.DEVNULL,
                                 stderr=subprocess.DEVNULL)
            except OSError:
                pass
        else:
            self.set_status("به‌روزرسانی انجام نشد.")
            log("update: failed: %s" % detail)

    def _back_to_idle(self, status="hint"):
        self.phase = "idle"
        self.entry.configure(state="normal")
        self.set_status(status)

    def _on_probed(self, payload):
        server, ok, wine = payload
        if not ok and self.dialog(TEXTS["unreachable"], [TEXTS["run_anyway"], TEXTS["back"]]) != 0:
            log("server unreachable; player went back")
            self._back_to_idle()
            return
        n = self.settings.selected
        prefix = os.path.join(self.settings.profile_dir(n), "wineprefix")
        env = dict(os.environ)
        env.update({
            "WINEPREFIX": prefix,
            "WINEDEBUG": env.get("WINEDEBUG", "-all"),
            # the game needs neither Mono nor Gecko; their installer would block a fresh prefix
            "WINEDLLOVERRIDES": "mscoree,mshtml=",
            "FRUITCRAFT_SERVER": server,
            "FRUITCRAFT_PROFILE": str(n),
            "FRUITCRAFT_LOGDIR": win_path(LOG_DIR),
        })
        if not os.path.isdir(os.path.join(prefix, "drive_c")):
            self.set_status("preparing")
        threading.Thread(target=self._run_game, args=(wine, prefix, env), daemon=True).start()

    def _run_game(self, wine, prefix, env):
        if not os.path.isdir(os.path.join(prefix, "drive_c")):
            os.makedirs(prefix, exist_ok=True)
            log("creating Wine prefix %s" % prefix)
            try:
                subprocess.run([wine, "wineboot", "-u"], env=env, stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, timeout=600, check=False)
            except (OSError, subprocess.SubprocessError) as exc:
                log("wineboot: %s" % exc)
        cmd = [wine, ENGINE_EXE, win_path(MAIN_LUA)]
        log("starting engine: %s (cwd %s, server %s)" % (" ".join(cmd), ENGINE_DIR, env["FRUITCRAFT_SERVER"]))
        started = time.time()
        try:
            proc = subprocess.Popen(cmd, cwd=ENGINE_DIR, env=env, stdin=subprocess.DEVNULL,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                    start_new_session=True)
        except OSError as exc:
            log("engine start failed: %s" % exc)
            self.events.put(("start_failed", str(exc)))
            return
        log("engine pid %d" % proc.pid)
        self.events.put(("playing", None))
        renamed = False
        while proc.poll() is None:
            time.sleep(1.5)
            if not renamed and time.time() - started > 3:
                renamed = rename_window()
        ran = time.time() - started
        log("engine exited with %s after %d s" % (proc.returncode, ran))
        self.events.put(("ended", (proc.returncode, ran)))

    def _on_start_failed(self, err):
        self._back_to_idle()
        self.dialog(TEXTS["start_failed"], [TEXTS["ok"]])

    def _on_playing(self, _):
        self.phase = "playing"
        self.set_status("starting")
        self.withdraw()

    def _on_ended(self, payload):
        code, ran = payload
        self.deiconify()
        self.lift()
        self._back_to_idle("ended")
        log("session ended - back to the picker")
        if code not in (0, None) and ran < 30:
            self.dialog(TEXTS["crashed"] + "\n" + LOG_DIR, [TEXTS["ok"]])


def rename_window() -> bool:
    """Solar2D under Wine may keep the title "Corona Shell": rename it (xdotool, optional)."""
    xdo = shutil.which("xdotool")
    if not xdo:
        return True
    try:
        out = subprocess.run([xdo, "search", "--name", "^Corona Shell$"], capture_output=True,
                             text=True, timeout=5).stdout.split()
        for wid in out:
            subprocess.run([xdo, "set_window", "--name", "Fruitcraft", wid], timeout=5, check=False)
        return bool(out)
    except (OSError, subprocess.SubprocessError):
        return True


def main() -> int:
    log("=== Fruitcraft linux launcher %s (python %s, Pillow raqm: %s) ===" % (
        VERSION, sys.version.split()[0], RAQM))
    log("game: %s; profiles: %s; logs: %s" % (GAME, PROFILES, LOG_DIR))
    try:
        app = Launcher(Settings())
    except tk.TclError as exc:
        sys.stderr.write("Cannot open the launcher window: %s\n" % exc)
        return 1
    app.mainloop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
