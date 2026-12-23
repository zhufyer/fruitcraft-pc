# Fruitcraft PC

Portable **Windows** and **Linux** builds of the mobile game **Fruitcraft**
(v1.10.10760, from the official APK, MD5 `37780547e4172a1905a5abbfcdea0f04`),
running the game's original Lua bytecode on the official open-source
**Solar2D** (Corona) 2026.3738 Windows runtime.

> Personal, non-commercial port for testing. The game and all its content are
> © TOD Studio — see [NOTICE.md](NOTICE.md). Runtime licence:
> [LICENSE-Solar2D.txt](LICENSE-Solar2D.txt).

---

## فارسی

### دانلود و اجرا

فایل‌ها در [صفحهٔ Releases](https://github.com/zhufyer/fruitcraft-pc/releases) هستند.

**ویندوز ۱۰/۱۱ (۶۴ بیتی):** فایل `fruitcraft-v…-windows.zip` را در یک پوشهٔ خالی
استخراج کن و `Fruitcraft\Fruitcraft.exe` را اجرا کن.

**لینوکس:** پیش‌نیازها را نصب کن و `Fruitcraft` را اجرا کن:

```bash
sudo apt install python3 python3-tk python3-pil python3-pil.imagetk wine
cd Fruitcraft && ./Fruitcraft
```

### لانچر

* چهار پروفایل (پروفایل ۱ سمت راست). روی کارت بزن تا انتخاب شود، نام را در
  کادر «نام:» بنویس. «ساخت پروفایل» اولین جای خالی را می‌سازد.
* «شروع» یا Enter بازی را اجرا می‌کند؛ بعد از بسته شدن بازی، لانچر برمی‌گردد.
* ردیف «سرور:»
  * **ایران** — `iran.fruitcraft.ir` (داخل ایران، بدون فیلترشکن)
  * **خودکار** — همان انتخاب خود بازی (ساعت ایران ← سرور ایران، وگرنه جهانی)،
    و اگر آن سرور جواب ندهد، سرور دیگر
  * **جهانی** — `global.fruitcraft.co` (خارج از ایران یا با فیلترشکن)
* اگر سرور انتخاب‌شده جواب ندهد، لانچر قبل از اجرا می‌پرسد («اجرا» / «بازگشت»).
* ردیف گرافیک (ویندوز): **«گرافیک: خودکار»** کارت گرافیک را بررسی می‌کند و اگر
  OpenGL 2.1 نداشت (درایور نصب‌نشده، ماشین مجازی، ریموت دسکتاپ) خودش با گرافیک
  نرم‌افزاری اجرا می‌کند؛ **«گرافیک: ایمن»** همیشه گرافیک نرم‌افزاری (Mesa llvmpipe،
  کندتر) است. اگر بازی پنجرهٔ خطای OpenGL داد، لانچر خودش با گرافیک ایمن دوباره اجرا می‌کند.
* بازی مثل گوشی افقی است و در پنجره با حفظ نسبت (letterbox) جا می‌شود.
* در ویندوز هر پروفایل ذخیره و شناسهٔ دستگاه جدا دارد (پروفایل ۱ همان داده‌های
  نسخه‌های قبل است). در لینوکس هر پروفایل محیط Wine جدا دارد.

### اگر مشکلی بود

این دو فایل را بفرست (کنار `Fruitcraft.exe`؛ اگر آن پوشه قابل نوشتن نباشد در
`%LOCALAPPDATA%\Fruitcraft\logs`):

* `fruitcraft.log` — لانچر (سرور، بررسی اتصال، اجرای موتور، کد خروج)
* `fruitcraft-engine.log` — خود بازی (خطاها، `player/load`، وضعیت صفحه)

---

## English

### Download and run

Get the zips from the [Releases page](https://github.com/zhufyer/fruitcraft-pc/releases).

| Platform | Package | How |
|---|---|---|
| Windows 10/11 x64 | `fruitcraft-v…-windows.zip` | extract to an empty folder, run `Fruitcraft\Fruitcraft.exe` |
| Linux x86-64 | `fruitcraft-v…-linux.zip` | `sudo apt install python3 python3-tk python3-pil python3-pil.imagetk wine`, then `./Fruitcraft` |

Fedora: `sudo dnf install python3-tkinter python3-pillow-tk wine` ·
Arch: `sudo pacman -S tk python-pillow wine`. `xdotool` is optional (renames the
game window under Wine).

### What the launchers do

* Four profiles, right-to-left Persian UI drawn with the game's own splash art,
  logo and fonts.
* Server switch: **Iran** / **Auto** / **Global**. The choice is passed to the
  game as `FRUITCRAFT_SERVER=mycountry|global`. *Auto* keeps the game's own
  preference (Iran when the PC clock is on Iran time, otherwise Global) when
  that host answers, and switches to the other one only when it does not.
  The game itself picked the server from the timezone alone, which is what left
  players abroad or on a VPN on a frozen black loading screen.
* The server is probed (real HTTPS request) on a worker thread; an unreachable
  server asks "start anyway / back" instead of hanging.
* Starts the runtime, watches it (by process, never blocking on a hung window),
  maximises a small/portrait window once, reports a crash or a window that stops
  responding for 30 s, and returns to the picker when the game exits.
* Graphics toggle (Windows): **«گرافیک: خودکار»** (Auto) probes the OpenGL
  driver and uses the software-OpenGL engine copy (`engine-softgl\`, Mesa
  llvmpipe) when the driver lacks OpenGL 2.1; **«گرافیک: ایمن»** (Safe) always
  uses it. When the engine still shows its OpenGL error, the launcher restarts
  it once with software OpenGL. Choice stored in `%APPDATA%\Fruitcraft\graphics.txt`.
* Windows: profiles 2–4 get their own save folder and device id inside the
  engine sandbox (`FRUITCRAFT_PROFILE_ISOLATION`); profile 1 keeps the 0.1.x
  data. Linux: one Wine prefix per profile.

Settings and data:

| | Windows | Linux |
|---|---|---|
| profiles, last profile | `%APPDATA%\Fruitcraft\profiles\pN\profile.txt`, `lastprofile.txt` | `~/.local/share/Fruitcraft/profiles/pN/`, `last.txt` |
| server choice | `%APPDATA%\Fruitcraft\server.txt` | `~/.config/fruitcraft/server.txt` |
| logs | next to `Fruitcraft.exe`, else `%LOCALAPPDATA%\Fruitcraft\logs` | next to `fruitcraft.py`, else `~/.local/state/fruitcraft` |

## Package layout

```
Fruitcraft/                       (Windows zip)
├── Fruitcraft.exe                launcher (Rust, launcher/windows)
├── engine/                       Solar2D 2026.3738 runtime
│   ├── Corona.Shell.exe, CoronaLabs.Corona.Native.dll, lua.dll, …
│   └── Resources/
├── engine-softgl/                same runtime + Mesa llvmpipe opengl32.dll ("safe" graphics)
└── data/                         the game
    ├── main.lua                  desktop bootstrap (ours)
    ├── config.lua, build.settings  landscape, 320×480..568 content, letterBox (ours)
    ├── plugin/                   no-op stubs for the mobile plugins (ours)
    └── main.lu, *.lu, Assets-SD/, fonts/, …   original game files, unmodified

Fruitcraft/                       (Linux zip)
├── Fruitcraft                    shell entry point (dependency check)
├── fruitcraft.py                 launcher (Python 3 + Tk + Pillow)
├── labels/                       pre-shaped Persian labels (fallback without libraqm)
└── game/engine, game/data        same as above, run through Wine
```

## Repository layout

| Path | What |
|---|---|
| `launcher/windows/` | Windows launcher (Rust, `windows-sys` + `png`). `src/` platform-independent modules (settings, layout, server choice, art, logging, paths) with unit tests; `src/win/` the Win32 UI, probe, engine supervisor, alerts. `res/` icon, manifest, version info. |
| `launcher/linux/` | Linux launcher, its unit tests and `tools/make_labels.py`. |
| `game/engine/` | Solar2D runtime (binary, from Corona Labs). |
| `game/data/` | Game data. Only `main.lua`, `config.lua`, `build.settings` and `plugin/` are ours. |
| `game/original/resource.car` | The APK's original archive, kept unmodified for reference — **never** shipped (it forces a portrait 320×480 window). |
| `tests/lua/` | Bootstrap tests against a stubbed Solar2D API (`lua5.1`). |
| `scripts/package.sh` | Builds both zips. |
| `.github/workflows/build.yml` | CI: lint, tests, cross-build, packaging, Windows smoke test with screenshots. |
| `docs/` | Audit of 0.1.13, package READMEs, screenshots. |

## Building

```bash
# toolchain (Debian/Ubuntu)
sudo apt install gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 lua5.1 zip \
                 python3-tk python3-pil python3-pil.imagetk
rustup target add x86_64-pc-windows-gnu

# tests
(cd launcher/windows && cargo test && cargo clippy --target x86_64-pc-windows-gnu -- -D warnings)
python3 -m unittest discover -s launcher/linux/tests
lua5.1 tests/lua/test_bootstrap.lua

# zips -> dist/
scripts/package.sh
```

After changing a Persian text of the Linux launcher, run
`python3 launcher/linux/tools/make_labels.py` (needs Pillow with libraqm).

## Proven desktop fixes (kept in the bootstrap)

* old mobile engine → "scenegraph start lu" crash → Solar2D 2026 runtime.
* Lua 5.1 engine: `loadstring` and `read("*a")` (not `load(string)`/`read("a")`).
* Real plugin stubs, so `require "plugin.notifications.v2"` is never nil.
* No `resource.car` in the data folder (its config forced a portrait window).
* `config.lu` runs (it defines `_serverType`, `_profanityList`, metadata), then the
  landscape content block is re-applied.
* `_mainLang = "fa"`: the game's Persian data set, not the OS timezone.
* Landscape like the phone: `build.settings` sets `landscapeRight/Left` and a
  maximized 1280×720 window; `config.lua` uses the game's own 320×480..568
  content area with `letterBox`.

## Notes

* The game is an online client: without its server it stays on the loading screen.
* Ads, in-app purchases and analytics are mobile-only and stubbed out.
* The repository keeps sources only; zips are release assets (`.gitignore`d).
* Audit of the 0.1.x code base: [docs/AUDIT.md](docs/AUDIT.md).
