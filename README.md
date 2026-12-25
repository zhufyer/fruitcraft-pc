<p align="center">
  <img src="docs/brand/zhufyer-play-title.png" alt="ZHUFYER PLAY" width="420">
</p>

# Fruitcraft PC

Published by **ZHUFYER PLAY** · developed by **ZHUFYER DEV**.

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

**ویندوز ۱۰/۱۱ (۶۴ بیتی):** فایل `fruitcraft-v…-setup.exe` را اجرا کن و «نصب» را
بزن (فقط برای کاربر خودت، بدون نیاز به دسترسی مدیر؛ میانبر دسکتاپ و منوی استارت؛
حذف از «برنامه‌های نصب‌شده»ی ویندوز). نسخهٔ بدون نصب: `fruitcraft-v…-windows.zip`
را در یک پوشهٔ خالی استخراج کن و `Fruitcraft\Fruitcraft.exe` را اجرا کن.

**لینوکس:** پیش‌نیازها را نصب کن و `Fruitcraft` را اجرا کن:

```bash
sudo apt install python3 python3-tk python3-pil python3-pil.imagetk wine
cd Fruitcraft && ./Fruitcraft
```

### لانچر (ویندوز، ۰٫۲٫۲)

* ظاهر تازه به سبک **ZHUFYER PLAY** (زمینهٔ تیره، سبز #16C45F، برچسب‌های زاویه‌دار)؛
  در شروع، لوگوی ZHUFYER PLAY وسط صفحه ظاهر می‌شود و بعد به بالای لانچر می‌رود (با کلیک رد می‌شود).
* پنجرهٔ بی‌حاشیه با هنر خود بازی و فونت وزیرمتن؛ پروفایل‌ها در ستون سمت راست،
  زبانه‌های «خانه»، «حساب»، «تنظیمات» و «درباره»، و دکمهٔ بزرگ «بازی» (یا Enter).
  روی صفحه‌های کوچک (۱۰۲۴×۷۶۸) هم کامل جا می‌شود.
* **هر پروفایل یک حساب جدای بازی است** (پوشهٔ ذخیره و شناسهٔ دستگاه جدا). «+ پروفایل تازه»
  (یا Ctrl+N) یعنی حساب تازه. **تعداد پروفایل‌ها محدودیت ندارد** (ستون پروفایل‌ها اسکرول می‌شود).
* **کارت حساب هر پروفایل** (از داده‌های خود بازی، بدون تغییر بازی): نام بازیکن، سطح، کد بازیابی،
  نوار پیشرفت دستاوردها، زمان آخرین همگام‌سازی، و صفحه‌های «قهرمان‌ها» و «کارت‌ها».
* **حالت دیباگ** (پیش‌فرض خاموش): فایل `debug.config` کنار لانچر یا «تنظیمات ← دیباگ»؛
  «میز کار دیباگ»: یک پنجره با سه ستون — کنسول Lua (راهنما، تاریخچه، تکمیل خودکار، اجرای کد
  فقط در همین بازیِ محلی و فقط با `lua_console = 1`)، خود بازی در ستون وسط (نسبت تصویر حفظ
  می‌شود) و بازرس (درخواست‌های زنده، جدول داده‌های بازی با تصاویرش، ابزارها). ارتباط فقط روی
  127.0.0.1 با توکن تصادفی؛ سمت سرور فقط‌خواندنی است. اطلاعات حساس پوشانده می‌شود.
* زبانهٔ «حساب»: تغییر نام، **کد بازیابی حساب** (از فایل خود بازی خوانده می‌شود) و
  شناسهٔ دستگاه با دکمهٔ «کپی»، باز کردن پوشهٔ ذخیره، **پشتیبان‌گیری** در یک فایل
  `*.fcbackup` و **بازیابی** آن در یک پروفایل تازه (روی همین یا کامپیوتر دیگر)، حذف پروفایل
  (اطلاعات بازی روی دیسک می‌ماند).
* بازی بدون نوار عنوان و با آیکون فروت‌کرفت اجرا می‌شود: **تمام‌صفحه** یا **پنجرهٔ بزرگ**
  (۷۰/۸۵/۱۰۰٪ صفحه) از «تنظیمات»؛ در بازی **F11** بین این دو جابه‌جا می‌کند.
* بعد از بسته شدن بازی (Alt+F4)، لانچر برمی‌گردد.
* سرور
  * **ایران** — `iran.fruitcraft.ir` (داخل ایران، بدون فیلترشکن)
  * **خودکار** — همان انتخاب خود بازی (ساعت ایران ← سرور ایران، وگرنه جهانی)،
    و اگر آن سرور جواب ندهد، سرور دیگر
  * **جهانی** — `global.fruitcraft.co` (خارج از ایران یا با فیلترشکن)
* اگر سرور انتخاب‌شده جواب ندهد، لانچر قبل از اجرا می‌پرسد («اجرا» / «بازگشت»).
* گرافیک (ویندوز): **«خودکار»** کارت گرافیک را بررسی می‌کند و اگر
  OpenGL 2.1 نداشت (درایور نصب‌نشده، ماشین مجازی، ریموت دسکتاپ) خودش با گرافیک
  نرم‌افزاری اجرا می‌کند؛ **«ایمن»** همیشه گرافیک نرم‌افزاری (Mesa llvmpipe،
  کندتر) است. اگر بازی پنجرهٔ خطای OpenGL داد، لانچر خودش با گرافیک ایمن دوباره اجرا می‌کند.
* بازی مثل گوشی افقی است و در پنجره با حفظ نسبت (letterbox) جا می‌شود.
* پروفایل ۱ همان داده‌های نسخه‌های قبل است. در لینوکس هر پروفایل محیط Wine جدا دارد.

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
| Windows 10/11 x64 | `fruitcraft-v…-setup.exe` | run it, press «نصب» (per-user install, no admin rights, shortcuts, uninstall from *Installed apps*; silent: `--silent [--dir D] [--no-shortcuts]`) |
| Windows 10/11 x64, portable | `fruitcraft-v…-windows.zip` | extract to an empty folder, run `Fruitcraft\Fruitcraft.exe` |
| Linux x86-64 | `fruitcraft-v…-linux.zip` | `sudo apt install python3 python3-tk python3-pil python3-pil.imagetk wine`, then `./Fruitcraft` |

Fedora: `sudo dnf install python3-tkinter python3-pillow-tk wine` ·
Arch: `sudo pacman -S tk python-pillow wine`. `xdotool` is optional (renames the
game window under Wine).

### What the launchers do

* Windows (0.2.2): a borderless launcher window in the **ZHUFYER PLAY** brand
  style (dark `#0A0C19`, green `#16C45F`, bold condensed display words, angled
  tags), right-to-left Persian UI with the game's own art and the Vazirmatn
  font: scrolling profiles sidebar (no limit on profiles), Home / Account /
  Settings / Info tabs, a big angled Play button. It opens with a short intro
  (the ZHUFYER PLAY title fades in, then slides into the header while the
  launcher fades in; click to skip) and scales down to fit small screens
  (1024 x 768).
* **Account card** (Windows): per profile, the player's name, level, recovery
  code, achievements progress and the heroes / cards the account owns, read
  from the game's own data: the bootstrap writes `profile-snapshot.json` into
  the profile's save folder from the game's parsed player after each
  `player/load` and on scene changes (the original bytecode is untouched;
  names and icons come from the game's own `Data.BaseCards` /
  `Data.BaseFruits` and fruit images). "Last synced" shows when the game last
  wrote it.
* **Debug mode** (off by default): `debug.config` next to `Fruitcraft.exe`
  (commented in Persian and English; also editable in Settings → Debug):
  `enabled`, `console`, `network`, `network_bodies`, `values`, `scenes`,
  `errors`, `print`, `log_to_file`, `verbose`, `mask_secrets`, `lua_console`.
  When on, the game opens inside the **debug workbench** (0.2.4): one window,
  three columns — LEFT the Lua console (built-in help, history, Tab
  completion; eval/modify in the local game process only, off unless
  `lua_console = 1`), CENTER the game itself (its window re-parented into the
  column, aspect kept; docked over the column if Windows refuses), RIGHT the
  inspector (live requests with type / status badges and pretty JSON, tables
  of the profile snapshot, `Data.*` catalogs and player models with the game's
  pictures, tools: re-sync, fetch fresh data, export JSON / CSV, clear cache,
  save folder, scene list). The bootstrap talks to it over 127.0.0.1 with a
  random per-session token. Since 0.2.5 the requests pane shows the game's
  encrypted API traffic (`edata=…`, XOR + base64) in plain text: each request
  is captured before the game's own `xorEncrypt` and each answer after its own
  `xorDecrypt` (both wrapped in the bootstrap, original files untouched), with
  endpoint, query / form fields, headers, timing and pretty JSON — «متن ساده»
  (decoded, default) and «خام» (raw wire). Real secrets (tokens, passwords,
  restore key, device id, cookies) are masked; "Show secrets" reveals them on
  this PC only. Console words `req`, `req <n>`, `last` print them.
  Server side it is read-only: it only repeats the
  game's own read endpoints, and requests from console code to any other
  endpoint are refused. The stream also goes to `fruitcraft-debug.log`.
  Secrets are masked.
* **Every profile is a separate game account** (Windows): the bootstrap gives
  profile N its own save folder (`Documents\fruitcraft-profile-N`, profile 1
  keeps the plain folder of older versions) - every engine call that names the
  Documents folder is redirected - and its own device id, kept in
  `fruitcraft-pc-device.txt` inside that folder (profile 1 and 0.2.x profiles
  keep the id they had; a new profile gets a new random one = a new account).
  The Account tab shows the account's recovery code (`restoreKey` from the
  game's own `settings.txt`, local files only), the device id and the save
  folder, and backs the account files up to a `.fcbackup` file / restores one
  into a new profile (the bootstrap moves the files in at the next start).
* The game window is made borderless with Fruitcraft's icon: full screen or a
  large 16:9 window (70/85/100 % of the screen), F11 in the game switches. The
  Solar2D shell's own icon resource is replaced by Fruitcraft's at packaging
  time (rcedit, CI), so the task bar shows the game's icon too.
* Server switch: **Iran** / **Auto** / **Global**. The choice is passed to the
  game as `FRUITCRAFT_SERVER=mycountry|global`. *Auto* keeps the game's own
  preference (Iran when the PC clock is on Iran time, otherwise Global) when
  that host answers, and switches to the other one only when it does not.
  The game itself picked the server from the timezone alone, which is what left
  players abroad or on a VPN on a frozen black loading screen.
* The server is probed (real HTTPS request) on a worker thread; an unreachable
  server asks "start anyway / back" instead of hanging.
* Starts the runtime, watches it (by process, never blocking on a hung window),
  places its window, reports a crash or a window that stops responding for
  30 s, and comes back when the game exits.
* Graphics toggle (Windows): **«گرافیک: خودکار»** (Auto) probes the OpenGL
  driver and uses the software-OpenGL engine copy (`engine-softgl\`, Mesa
  llvmpipe) when the driver lacks OpenGL 2.1; **«گرافیک: ایمن»** (Safe) always
  uses it. When the engine still shows its OpenGL error, the launcher restarts
  it once with software OpenGL. Choice stored in `%APPDATA%\Fruitcraft\graphics.txt`.
* Linux: one Wine prefix per profile.

Settings and data:

| | Windows | Linux |
|---|---|---|
| profiles, last profile | `%APPDATA%\Fruitcraft\profiles\pN\profile.txt`, `lastprofile.txt` | `~/.local/share/Fruitcraft/profiles/pN/`, `last.txt` |
| server choice | `%APPDATA%\Fruitcraft\server.txt` | `~/.config/fruitcraft/server.txt` |
| graphics, window mode | `%APPDATA%\Fruitcraft\graphics.txt`, `window.txt` | - |
| account info from the game | `%APPDATA%\Fruitcraft\profiles\pN\game.txt`, `<save folder>\profile-snapshot.json` | - |
| debug mode | `debug.config` next to `Fruitcraft.exe`; stream `fruitcraft-debug.log` in the logs folder | `game/debug.config` (log file only) |
| install (setup.exe) | `%LOCALAPPDATA%\Programs\Fruitcraft PC\`, `HKCU\…\Uninstall\FruitcraftPC` | - |
| logs | next to `Fruitcraft.exe`, else `%LOCALAPPDATA%\Fruitcraft\logs` | next to `fruitcraft.py`, else `~/.local/state/fruitcraft` |

## Package layout

```
Fruitcraft/                       (Windows zip)
├── Fruitcraft.exe                launcher (Rust, launcher/windows)
├── debug.config                  debug-mode switches (off by default, commented FA/EN)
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
| `launcher/windows/` | Windows launcher (Rust, `windows-sys` + `png`). `src/` platform-independent modules (settings, layout, accounts/backups, window placement, server choice, art, logging, paths) with unit tests; `src/win/` the Win32 UI, GDI text, probe, engine supervisor, alerts, clipboard/dialogs. `res/` icon, manifest, version info, Vazirmatn fonts (OFL). |
| `installer/windows/` | `fruitcraft-setup.exe` (Rust): per-user installer/uninstaller window, silent mode. The game package is appended to it (`scripts/make-setup.py`). |
| `launcher/linux/` | Linux launcher, its unit tests and `tools/make_labels.py`. |
| `game/engine/` | Solar2D runtime (binary, from Corona Labs). |
| `game/data/` | Game data. Only `main.lua`, `config.lua`, `build.settings` and `plugin/` are ours. |
| `game/original/resource.car` | The APK's original archive, kept unmodified for reference — **never** shipped (it forces a portrait 320×480 window). |
| `tests/lua/` | Bootstrap tests against a stubbed Solar2D API (`lua5.1`). |
| `tests/original-files.sha256` | Checksums of every original game file (CI checks they stay byte-identical). |
| `tests/windows/smoke.ps1` | End-to-end Windows test: silent install/uninstall, setup pages, launcher tabs, game to ChooseDeck borderless, second profile = second account. |
| `scripts/package.sh` | Builds both zips and the setup program. |
| `scripts/make-setup.py` | Re-zips the Windows package and appends it to the setup program. |
| `.github/workflows/build.yml` | CI: lint, tests, cross-build, packaging, engine icon (rcedit), setup, Windows smoke test with screenshots. |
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
* Landscape like the phone: `build.settings` sets `landscapeRight/Left` (the
  Windows launcher then makes the window borderless and places it);
  `config.lua` uses the game's own 320×480..568 content area with `letterBox`.

## Notes

* The game is an online client: without its server it stays on the loading screen.
* Ads, in-app purchases and analytics are mobile-only and stubbed out.
* The repository keeps sources only; zips are release assets (`.gitignore`d).
* Audit of the 0.1.x code base: [docs/AUDIT.md](docs/AUDIT.md).
