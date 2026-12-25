# Changelog

## v0.2.5 - readable traffic in the debug workbench

Pre-release (branch `v0.2.5`). Normal (non-debug) mode is unchanged: nothing
below runs unless `debug.config` has `enabled = 1`.

**Requests and answers in plain text**
* The game does not send its API calls in the clear: `Utils.Network` sends
  `edata=<urlEncode(xorEncrypt(json))>&version=2`, and every answer from its
  API host is run through `xorDecrypt` (a repeating-key XOR with a key built
  into the game, wrapped in base64; both functions live in `Utils.Toolbox`).
  0.2.4 showed only those encrypted bytes.
* The bootstrap (`main.lua`) now wraps the game's own `xorEncrypt` /
  `xorDecrypt` once `Utils.Toolbox` is loaded (original bytecode untouched):
  a request is captured **before** encryption (the JSON handed to
  `xorEncrypt`, used only when its output is exactly the body's `edata`,
  otherwise the game's own `xorDecrypt` of the `edata`), an answer **after**
  decryption (what `xorDecrypt` returned while that request's handler ran).
  The wrappers return exactly what the originals return.
* Requests pane detail: «متن ساده» (default) – endpoint, method, query and
  form fields, request / response headers, status, timing, decoded request and
  answer as pretty JSON; «خام» – the raw wire body and answer. Repeated
  ("fetch fresh") requests are decoded too.
* Secrets: only real ones are masked in the decoded view (tokens, passwords,
  restore key, device ids, cookies). **Show secrets** asks the game for the
  unmasked copy of the selected request (kept in memory for the last 200
  requests, local only, never exported); **Hide secrets** forgets it.
* Console words: `req` lists the newest requests with their numbers,
  `req <n>` prints request n decoded with its answer, `last` the newest
  answered one.
* Exports (JSON) carry `request_decoded`, `response_decoded` and the headers
  beside the raw bodies (masked).
* The bridge reads bytes, so a stray non-UTF-8 byte can no longer drop it.

**Unchanged rules**: server side read-only (only the game's own read
endpoints are repeated, unchanged; after Lua eval is on every non-read request
is BLOCKED), 127.0.0.1 only with a per-session token, original game files
byte-identical (`tests/original-files.sha256`).

**Tests**: Lua bootstrap tests with a game-like Toolbox (capture before
encryption / after decryption, masking, show secrets, fetch fresh, debug off =
nothing wrapped); Rust unit tests for both views, forms, export and console
words; the Windows smoke reads the detail panel of the real `player/load`
(decoded JSON with `avatar_id`, raw view differs) and shoots both views.

## v0.2.4 - debug workbench (debug mode only)

Pre-release (branch `v0.2.4`). Normal (non-debug) mode is unchanged.

**One window, three columns** (opens with the game when `debug.config` has
`enabled = 1` and `console = 1`; the theme is the launcher's own)
* **LEFT – Lua console**: built-in guide (`help`), history (Up / Down, kept in
  `fruitcraft-console-history.txt`), Tab completion of globals, table members,
  class methods and `Data.*` catalogs, helpers `dump`, `keys`, `scene`,
  `snapshot`, `find`. The guide is re-flowed to the console column when it is
  shown (long lines wrap with a hanging indent instead of scrolling sideways). Eval / modify runs in the local game process only and is
  OFF by default (`lua_console = 0`; the console's button or `eval on` turns it
  on and writes the file).
* **CENTER – the game**: the engine's window is re-parented into the column as
  a child window, its aspect ratio kept; if Windows refuses, it is docked over
  the column instead and the header says so.
* **RIGHT – inspector**: Live requests (time, type READ / WRITE / REPLAY /
  BLOCKED, method, endpoint, status, duration; colour badges; pretty JSON
  detail; copy; repeat for read endpoints), Table (profile snapshot lists, the
  game's `Data.*` catalogs, `mainPlayer` models; sortable by column,
  filterable, with the game's own pictures), Tools (re-sync the profile
  snapshot, fetch fresh data through the game's own `player/load`, export JSON
  / CSV into `exports\`, clear cache, open the save folder, scene list).

**Transport and safety**
* 127.0.0.1 only: the launcher listens on a random port and gives the game a
  random 128-bit token per session; a connection without it is dropped. The
  token is never logged.
* Server side read-only: the workbench only repeats the game's own read
  endpoints, unchanged (no forged or modified game-state, purchase or reward
  requests). While console code runs (or a function it defined is on the
  stack) any request to another endpoint is refused and listed as BLOCKED.
* Tests: Rust unit tests for the protocol, request list, tables, history,
  completion and layout; Lua tests for the bridge with a fake socket (hello and
  token, events, eval off/on, guard, completion, tables, fetch fresh); Windows
  smoke drives the workbench and screenshots each pane.

## v0.2.3 - game window modes and sizes, profile delete, buildings / achievements / resources

Pre-release (branch `v0.2.3`).

**Game window (Settings → نمایش)**
* Three modes: windowed (new default: a normal window with title bar and
  sizing frame whose client area is exactly the chosen size, default
  1280×720), borderless window, full screen. F11 in the game toggles full
  screen ↔ the chosen mode for the session (the chosen mode is kept).
* Sizes 960×540, 1280×720, 1366×768, 1600×900, 1920×1080 or a custom size
  (typed as `1440x810`, Persian digits accepted). A size that does not fit
  the screen becomes the largest preset that does.
* «اندازه و جای پنجره را به خاطر بسپار» (on by default): the game opens
  where it was last, with the size the player dragged it to (kept on screen).
* `window.txt` is now `<mode> <W>x<H> remember=<0|1> [rect=x,y,w,h]`; 0.2.2
  files fall back to the new default.

**Profiles**
* Delete from the trash icon on each row, the right-click menu
  (تغییر نام / پشتیبان‌گیری / حذف) or the Delete key; one in-window dialog
  with «اول پشتیبان بگیر» and the optional «حذف اطلاعات ذخیره‌شده این پروفایل
  هم», which removes only that profile's own `fruitcraft-profile-N` folder
  (profile 1: only the game's account files in the plain save folder).
* Deleting the last profile creates a fresh «پروفایل ۱».
* The sidebar shows the in-game player name unless the profile was given a
  name of its own.

**Account**
* New sub pages «ساختمان‌ها» (gold mine, bank, tribe buildings with level and
  cards, then the resources: gold, nectar, XP, rank, power, league, wins,
  losses, tribe — each with the game's own icon) and «دستاوردها» (every
  achievement of the game with its image; locked ones faded). Keys 1-5.
* The bootstrap snapshot carries buildings, the full achievement list, tribe
  rank and bank balance (read from the game's own models, nothing sent).

## v0.2.2 - ZHUFYER PLAY launcher, account card, debug mode, accounts per profile, borderless game, installer, auto-update

Pre-release (branch `v0.2.2`).

**Auto-update**
* The launcher reads the release manifest
  `https://dev.staffwind.ir/fruitcraft-pc/latest.json` at start (switch
  «بررسی خودکار به‌روزرسانی» in Settings, `update.txt`) and on «بررسی
  به‌روزرسانی» in the Info tab. A newer version opens a ZHUFYER PLAY dialog
  with the Persian release notes, a progress bar and the download source.
* Downloads come through the website's `/dl/fruitcraft-pc/<tag>/<file>`
  mirror first (reachable from Iran), the GitHub release URL second; the
  file must match the manifest's size and SHA-256 before it is used.
* Installed copies: the verified setup runs silently
  (`--silent --update --launch --dir <same folder>`): it waits for the
  launcher to close, installs per user into the same folder, keeps the
  shortcuts, profiles, game saves and `debug.config`, and starts the
  launcher again (`%TEMP%\FruitcraftUpdate\setup.log`). Portable zip copies
  download the new zip and open its folder. Linux: a dialog offers the new
  Linux zip, downloaded and verified into `~/Downloads`.
* `FRUITCRAFT_UPDATE_URL` overrides the manifest URL (`off` disables);
  CI updates the installed release to a newer test build from a local fake
  manifest (dead first mirror, wrong hash refused, right hash installed).

**Profile picture = the game's avatar**
* The account snapshot now carries the avatar the player picked in the game:
  `player/load` → `avatar_id`; `Models.Player` sets `mainPlayer.avatar =
  Data.Avatars.getAvatarByID(avatar_id)` (`{id, image}`), and the image is the
  game's own asset `Assets-SD/Avatars/Avatar<id>.png` (128 px, @2x 256 px).
  The launcher cuts it to a circle for the sidebar row, the bottom summary
  and the account card; profiles without a snapshot keep the coloured letter.

**Brand (ZHUFYER PLAY publisher, ZHUFYER DEV developer)**
* Launcher and installer redrawn in the brand-kit style: dark `#0A0C19` base,
  green `#16C45F` accent, bold condensed upper-case display words
  (Bahnschrift Condensed, Impact fallback), angled "tag" shapes like the
  PLAY / DEV badges for buttons, tabs, segments and labels. The game's own
  Fruitcraft art stays on the home page and in the installer's side panel.
* Start-up: one continuous transition in the launcher window: the ZHUFYER
  PLAY title fades in centred and holds (~1 s), then slides up and shrinks
  into its place in the header while the launcher fades in under it
  (~2.3 s in all; a click or a key skips it).
* New «درباره» (Info) tab: ZHUFYER PLAY (publisher) and ZHUFYER DEV
  (developer) logos, launcher / game / engine versions, install and data
  folders. README uses the brand titles.

**Launcher (Windows)**
* Borderless dark window, right to left, Vazirmatn font (OFL, embedded).
  Tabs «خانه / حساب / تنظیمات / درباره», big angled «بازی» button.
  Keyboard: Enter play, Ctrl+Tab tabs, 1-3 sub-pages, Up/Down profiles,
  PageUp/PageDown scroll, Ctrl+N new profile.
* Fits small screens: drawn at 1000 x 640 and scaled to the work area
  (1024 x 768 with a task bar shows everything; text stays sharp).
* **No limit on profiles** (0.2.1: eight). The sidebar scrolls (mouse wheel,
  thin scroll bar); create, rename and delete freely. Ids are never reused,
  so a new profile is always a new game account.
* **Account card per profile, read from the game itself** (nothing in the
  game is changed): player name, level, gold / nectar / xp, recovery code
  (copy), achievements progress bar (unlocked of total), "last synced"
  time, and the «قهرمان‌ها» (heroes) and «کارت‌ها» (cards) pages listing what
  the account owns with the game's own fruit icons and names (count and
  power per card kind; the active hero is marked). Empty state until the
  profile has been played. The bootstrap writes `profile-snapshot.json` into
  the profile's save folder from the game's parsed player (`_G.mainPlayer`)
  after every `player/load` answer and on scene changes; names / icons come
  from the game's `Data.BaseCards` / `Data.BaseFruits`.
* «مدیریت» (manage) page: rename, device id, save folder, backup / restore /
  delete (as in 0.2.1).

**Debug mode (off by default)**
* `debug.config` next to the launcher files, commented in Persian and English:
  `enabled` (master), `console`, `network`, `network_bodies`, `values`,
  `scenes`, `errors`, `print`, `log_to_file`, `verbose` (0-3), `mask_secrets`.
* Settings → «دیباگ» mirrors it (master switch, nine switches, detail level,
  open console, edit the file in Notepad, logs folder) and edits the file in
  place, keeping its comments.
* Debug console window (stays open while the game runs): live requests and
  responses (status, size, bodies by detail level), player value changes
  (gold, level, xp, name, cards, …), scene / overlay changes, runtime errors,
  the game's `print` output; search filter (`net< -png`), pause / resume,
  clear, copy, save. It follows `fruitcraft-debug.log`, which the bootstrap
  writes (`network.request`, `composer` and `unhandledError` wrappers, a
  value watcher, `print`).
* Tokens, passwords, recovery codes, device ids, e-mail and phone numbers are
  masked (`***`) unless `mask_secrets = 0`.

**Accounts**
* Every profile is its own account: own save folder and own device id
  (`fruitcraft-pc-device.txt`, kept with the save, so it travels with a
  backup). Profile 1 and the 0.2.x profiles 2-4 keep their saves and ids.
* All engine calls that take the Documents folder are redirected per profile
  (0.2.x only redirected `pathForFile`, so downloaded card images of profiles
  2-4 went to the wrong folder).
* Account tab: recovery code (`restoreKey` from the game's `settings.txt`),
  device id and save folder (copy / open), backup to `*.fcbackup`, restore
  into a new profile, remove a profile (its data stays on disk).

**Game window**
* No title bar: borderless full screen or a large 16:9 window (70/85/100 %),
  chosen in the launcher; F11 in the game switches.
* Fruitcraft's icon on the window and the task bar (window icon set by the
  launcher; the Solar2D shell's icon resource replaced at packaging time).

**Installer**
* New `fruitcraft-v0.2.2-setup.exe`: borderless setup window (welcome,
  options, install, finish), per-user install without admin rights into
  `%LOCALAPPDATA%\Programs\Fruitcraft PC`, desktop / start menu shortcuts,
  uninstall entry in "Installed apps", "launch now". Silent:
  `--silent [--dir D] [--no-shortcuts]`, `uninstall.exe --uninstall --silent`.
  Game saves are kept on uninstall.

**Build and tests**
* CI checks that all 2750 original game files stay byte-identical
  (`tests/original-files.sha256`), builds the setup on a Windows runner and
  runs `tests/windows/smoke.ps1` (silent install/uninstall, setup pages,
  intro, launcher tabs, debug console off by default, game to ChooseDeck
  borderless, account snapshot, second profile = second account, ten
  profiles, debug mode on → console + request log, 1024 x 768 screen).
* CI fix: `cargo fmt` in the installer (`payload.rs`).

## v0.2.1 - the game runs on PCs without a graphics driver

**Graphics**
* The Solar2D runtime needs OpenGL 2.1; Windows without a real driver (basic
  display adapter, VM, remote desktop) only has OpenGL 1.1 and the engine
  stopped with "OpenGL 2.1 required". The Windows zip now also ships
  `engine-softgl\` = the same runtime + Mesa llvmpipe `opengl32.dll`
  (software rendering, licence in `MESA-LICENSE.txt`).
* New launcher toggle **«گرافیک: خودکار / ایمن»**: *Auto* probes the driver
  and uses software OpenGL only when needed; *Safe* always uses it. If the
  engine still shows its OpenGL error window, the launcher restarts it once
  with software OpenGL. Stored in `%APPDATA%\Fruitcraft\graphics.txt`.

**Game window**
* Landscape like the phone game: the original 320 x 480..568 content area with
  `letterBox` (0.2.0 used a 960x640 content area), maximized
  1280x720 landscape window.
* Bootstrap shims for the mobile-only `todNative` bridge, the store and the
  Android back key (the desktop runtime has none of them).

**Launcher**
* Shows the profile name used at start; no false "no window" log line after
  the game window was seen.

**Testing**
* New CI workflow `game-run`: starts the real game from the packaged zip on a
  Windows runner (llvmpipe) and under Wine, traces scenes, plays scripted taps
  (`tests/game-run/actions.txt`) and uploads screenshots. Verified: global
  server `player/load` 200, Loading -> TutorialStartScene -> ChooseDeck
  (card selection and the attack button of the first tutorial battle).

## v0.2.0 - full rewrite

Everything that ships is now built from this repository by a script and CI.
The full list of problems found in 0.1.13 is in [docs/AUDIT.md](docs/AUDIT.md).

**Repository**
* The 0.1.13 sources were never committed (server switch, fixed bootstrap,
  plugin stubs, Linux assets); the repo held 0.1.12/0.1.09-era code. All of it
  is rewritten here and matches what is packaged.
* Old release zips removed from git (history untouched), `.gitignore` added,
  dead C launcher, prebuilt `Fruitcraft.exe`/`icon.o`, `7za.exe` and the unused
  `FruitcraftEngine.exe` removed.
* Real layout: `game/engine/` (Solar2D runtime, once - no duplicate DLLs),
  `game/data/` (game + our bootstrap), `launcher/windows/`, `launcher/linux/`.
  `resource.car` moved out of the data folder to `game/original/`.
* `scripts/package.sh` builds both zips; GitHub Actions runs lint + tests,
  cross-builds the launcher, packages, and smoke-tests the Windows zip.

**Windows launcher (Rust)** - split into modules (`settings`, `layout`,
`server`, `art`, `paths`, `log`, `win/{ui,engine,probe,alert,sys}`), typed
`windows-sys` bindings instead of hand-written FFI, unit tests.
* Fixed: stack overflow in `WSAStartup`, wrong Uniscribe struct layouts,
  broken `CreateProcessW` junction calls, endless address loop in the probe,
  launcher hanging on a hung game window, hidden game window, global-mutex
  re-entrancy, "OK" button labelled "Cancel", wrong Persian letter forms.
* Text is shaped by Windows itself (`DrawTextW` + `DT_RTLREADING`) with the
  game's fonts loaded privately; anti-aliased cards and buttons with real alpha.
* Server probe is a real HTTPS request (WinHTTP, system proxy) on a worker
  thread; the window stays responsive and an unreachable server asks
  "اجرا / بازگشت" instead of blocking.
* Auto server = the game's own preference (Iran time zone → Iran) when it
  answers, the other server only when it does not.
* Engine started with `std::process::Command` (Unicode environment, quoted
  arguments), watched by process id, never blocked by a hung window; crash and
  "not responding" reports; back to the picker afterwards.
* Profiles 2-4 now really are separate on Windows (own save folder and device
  id via `FRUITCRAFT_PROFILE_ISOLATION`); profile 1 keeps the 0.1.x data.
* "Create profile" uses the first free slot and never overwrites; arrow keys
  follow the RTL layout; hand cursor and hover reset; name limited to 32 chars.
* Single instance, logs fall back to `%LOCALAPPDATA%` when the folder is
  read-only, log rotation, panic reporting, embedded manifest + version info.

**Linux launcher (Python)**
* Same layout, texts and behaviour as Windows; art and fonts read from the game.
* Probe and first-run `wineboot` run in the background - no frozen window.
* Persian shaped with Pillow/libraqm at run time (profile names too), with
  pre-rendered fallbacks for every fixed text; Persian dialogs.
* Passes `FRUITCRAFT_LOGDIR`, `FRUITCRAFT_PROFILE`; dependency check now
  covers `python3-pil.imagetk`; XDG paths compatible with 0.1.x.

**Lua bootstrap (`game/data/main.lua`)** - one copy, rewritten.
* Keeps every proven fix (Lua 5.1 `loadstring`/`read("*a")`, real plugin
  stubs, no `resource.car`, `config.lu` then landscape re-apply, `_mainLang="fa"`).
* Fixed: error handler on `runtime` (nil) → `Runtime`; alert shown before exit;
  stray debug print; unset `FRUITCRAFT_SERVER` now keeps the game's choice;
  network alert names the real host; one log file with rotation.
* Tested with `tests/lua/test_bootstrap.lua` against a stubbed Solar2D API.

## v0.1.13 - server switch inside the launcher (Iran / Auto / Global)

**The bug behind the black window.** `data/config.lu` picked the game server
from the computer's **timezone**: `+0330` meant the Iranian server, anything
else the global one. A laptop abroad (or with a VPN on) therefore asked
`iran.fruitcraft.ir` for its player, got nothing, and the game sat in the
loading scene forever - the black, "Not Responding" window.

**The fix: the server is now a launcher setting.**

* New row at the bottom of the launcher window: «سرور:» with three buttons,
  right to left ایران / خودکار / جهانی. The choice is written to
  `%APPDATA%\Fruitcraft\server.txt` (0/1/2) and passed to the game as
  `FRUITCRAFT_SERVER=mycountry|global`.
* `data/main.lua` reads that variable and sets `_serverType` / `_isMyCountry`
  itself, so the timezone no longer decides anything.
* The old "iran.fruitcraft.ir must answer or refuse to start" gate is gone.
  Auto (`خودکار`) probes both hosts and prefers the global one; an
  inconclusive probe no longer blocks the launch.
* The probe now runs on a worker thread with a hard timeout
  (`probe_with_timeout`). A dead host can never freeze the launcher again -
  the v0.1.12 probe could block forever inside Wine.
* The environment block is passed to the engine with
  `CREATE_UNICODE_ENVIRONMENT`. Without that flag Windows read our UTF-16
  block as ANSI, so the child never saw `FRUITCRAFT_SERVER` and every launch
  stayed on the Iranian server.
* Linux launcher: the same «سرور:» row, same `FRUITCRAFT_SERVER` variable,
  same preference file (`~/.config/fruitcraft/server.txt`).
* Launcher version string is now `v0.1.13`.

**Verified end to end** (clean zips extracted to an empty folder, two separate
Wine prefixes): picker -> جهانی -> شروع -> `servers: iran=false global=true`,
`game server = Some("global")`, engine starts, the deck-building scene of the
game appears in Persian, landscape, no crash.

## v0.1.12 - the black window explained and handled

**Root cause of the frozen black window.** The game is an online client: on
start it fetches the player from `https://iran.fruitcraft.ir/player/load`. When
that host cannot be reached, the loading scene never advances - the window
turns black and Windows marks it "Not Responding". Nothing in the game assets
can change that; what the launcher can do is explain it.

* Windows launcher: before starting the engine it performs a real TCP + TLS
  liveness probe against `iran.fruitcraft.ir:443` and, when the server does not
  answer, shows a Persian message ("check the connection / turn the VPN off")
  instead of launching a window that is doomed to hang.
* `data/main.lua`: watches `network.request` for `player/load`; after three
  failures it raises a Persian alert (covers a connection that drops mid-run).
* Windows launcher: the name row is fixed - the edit box stays inside the
  window (`EDIT_W=330`, right aligned) and the "نام:" label sits to its right.
* Launcher alerts use Tahoma with Persian right-to-left text and a Persian
  "باشه" button.
* Engine crash or hung window -> Persian message plus the location of
  `fruitcraft.log` / `fruitcraft-engine.log`, never a silent black window.
* After a session ends the launcher returns to the profile picker.
* Game window is placed with `SetWindowPos` on the desktop work area instead
  of an aggressive maximise.
* The same server precheck landed in the Linux launcher (`fruitcraft.py`).


Versioning: every bug fix ships as a new numbered release + zip asset.

## v0.1.11 — Linux build (tested end-to-end) + Windows window fix

Two assets in this release:
* `fruitcraft-v0.1.11-linux.zip` — native Linux launcher (Python + Tk + Pillow),
  the game itself runs through the system Wine with the same Solar2D 2026 runtime.
* `fruitcraft-v0.1.11-windows.zip` — the Windows build, now with real window sizing.

Linux specifics
* Fixed Persian strings are shaped with HarfBuzz (Pillow + libraqm) at build time
  into PNG labels, so the launcher looks identical regardless of the desktop's
  Arabic shaping support.
* RTL layout identical to the Windows launcher (profile 1 right-most, شروع /
  ساخت پروفایل / خروج, name field to the left of "نام:").
* Each profile gets its own Wine prefix: `~/.local/share/Fruitcraft/profiles/pN`.
* First run of a profile creates the Wine prefix (1–3 min, progress text shown);
  `WINEDLLOVERRIDES=mscoree,mshtml=` suppresses the Wine-Mono install dialog
  that would otherwise block start-up.
* Engine window is renamed from "Corona Shell" to "Fruitcraft" (via xdotool when
  available) and the launcher keeps running until the game exits.
* Verified on Wine 11.22 (staging, wow64) + Mesa llvmpipe on a plain X server:
  launcher → شروع → 960x640 landscape Persian splash → the game's loading scene.
  Persian renders correctly inside Wine without any font configuration.

Windows specifics
* The launcher now maximises the engine window and *checks* that it really grew
  (1288x808 in the test run), instead of assuming.
* If a `winelinux/bin/wine` runtime is bundled, `Fruitcraft.exe` restarts itself
  through it, so the same double-click works on Linux.
* Missing-engine message now points Linux users at the Linux package.


## v0.1.10 — engine migration to Solar2D 2026 (landscape fixed end-to-end)

* Runtime: official Solar2D 2026.3738 `Corona.Shell.exe` + `CoronaLabs.Corona.Native.dll`
  (64-bit, actively maintained) replaces the old Android-era engine that produced the
  "scenegraph start lu" crash. Old engine kept in the package only as fallback.
* Launcher is now engine-aware: prefers `engine/Corona.Shell.exe` (cwd = engine dir),
  falls back to `FruitcraftEngine.exe`, logs the chosen engine and command line.
* Nothing is redirected for the modern runtime (a redirected `%APPDATA%` makes it fault);
  profile junctions + env redirection apply only to the legacy engine.
* Bug fixes proven by real Wine runs:
  - `f:read("a")` (Lua 5.2 syntax) -> `read("*a")`
  - `load(string)` -> `loadstring` (Lua 5.1 engine)
  - plugin stubs written with `{{ }}` (invalid Lua) -> proper `plugin/*.lua` stubs,
    so `require "plugin.notifications.v2"` no longer returns nil (`cancelNotification` crash)
  - `resource.car` removed: the archive carried its own 320x480 SDK config and
    overrode every window setting, forcing a portrait window
  - `config.lu` runs again (defines `_serverType`, `_profanityList`, metadata) and the
    landscape content block is re-applied afterwards
  - game forced to its native Persian data set (`_mainLang = "fa"`)
* Window: `config.lua` 960x640, **no** `orientation` key. With an orientation the desktop
  shell selects a portrait device profile and the window comes up square/rotated.
  Launcher also verifies the window really grew (1288x808 in the test run).
* Tested end-to-end: launcher (RTL picker) -> شروع -> landscape splash with the Persian
  logo -> the game's own loading scene.


## v0.1.03b — 2026-11-26
- **Full launcher rewrite**: pure Win32 recursive copy of `data/*` into the
  app root — real files, no junctions/hardlinks/cmd.exe (antivirus-safe)
- Visible topmost progress window (game icon + percent) while preparing
- Runtime layout after first launch = the flat layout proven to launch
  (engine auto-detects `main.lua` at the app root)
- Guaranteed manual fallback: run `FruitcraftEngine.exe` → select
  `data\main.lua` (self-contained game data folder)
- Data validation accepts `main.lua` / `FCMain.lua` / `gamefiles/` layouts

## v0.1.02b — 2026-11-26
- **Fix "FCMain.lua is missing"**: bootstrap (`main.lua` / `config.lua`) now
  resolves game data from the app root, `data/`, or legacy `data/gamefiles/`
  (works no matter which build was extracted)
- Launcher validates the data folder (requires `FCMain.lua`) and auto-resolves
  legacy layouts instead of accepting an invalid folder
- Clear error dialog when game data is absent (no more raw Lua crash)
- All UI/window titles renamed to **Fruitcraft**

## v0.1.01b — 2026-11-26
- First portable build: `Fruitcraft.exe` launcher (official game icon) +
  official Solar2D 2026.3738 Windows runtime
- Game data in `data/` (362 Lua modules, assets, `resource.car`)
- Ads / IAP / analytics auto-disabled + safe plugin stubs
