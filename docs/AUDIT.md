# Audit of fruitcraft-pc v0.1.13 (before the v0.2.0 rewrite)

Every item was checked against the `main` branch at commit `9ae9505` and the
published v0.1.13 release zips. Line numbers refer to that commit.

## 1. The repository could not reproduce the release

| # | Problem | Where |
|---|---|---|
| 1.1 | The v0.1.13 commit only changed docs and screenshots. The source of the server switch (Windows launcher, Linux launcher and `main.lua`) was **never committed**: `FRUITCRAFT_SERVER` appears nowhere in the repo. | commit `9ae9505` |
| 1.2 | `launcher-rust/main.rs` is the **v0.1.12** launcher (still blocks the launch when `iran.fruitcraft.ir` does not answer, no server row, no `CREATE_UNICODE_ENVIRONMENT`). | `launcher-rust/main.rs:3131` |
| 1.3 | Both Lua bootstraps in git are **pre-v0.1.10** versions with the bugs the README says were fixed: `read("a")` + `load(string)` (`game/data/main.lua:39,41,66,68,86,88`), forced `windowMode` (`game/data/main.lua:57`). | `game/data/main.lua`, `game/main.lua` |
| 1.4 | The plugin stubs in git are still the invalid `local M = {{}}` / `setmetatable(M, {{ ... }})` Lua that crashed `require "plugin.notifications.v2"`. | `game/data/plugin/*.lua` |
| 1.5 | `game/data/resource.car` is still in the data folder (it overrides the window with a portrait 320x480 config); the release renamed it by hand. | `game/data/resource.car` |
| 1.6 | `build.settings` in git still has an `orientation` block, which the README says must not exist. The launcher even re-writes a `build.settings` **with** orientation when one is missing. | `game/build.settings`, `game/data/build.settings`, `main.rs:3045` |
| 1.7 | `game/data/config.lua` is missing; the release ships one. | release vs repo |
| 1.8 | The Solar2D runtime the launcher needs (`engine/Corona.Shell.exe`, `engine/Resources/`) is not in git; README documents a `game/engine/` folder that does not exist. The runtime DLLs sit in `game/` instead, and the release ships them **twice** (`game/` and `game/engine/`, ~14 MB of duplicates). | `game/`, README "Layout" |
| 1.9 | The Linux release has `assets/`, `labels/srv_*.png` and a 572-line `fruitcraft.py`; git has none of the assets, none of the server labels and a 451-line launcher. | `linux/` |
| 1.10 | A prebuilt `Fruitcraft.exe` (v0.1.12) and `icon.o` object file are committed instead of being built. | `game/Fruitcraft.exe`, `launcher-rust/icon.o` |
| 1.11 | No build script, no CI: the zips were assembled by hand, which is how 1.1–1.9 happened. | — |

## 2. Windows launcher (`launcher-rust/main.rs`, 3452 lines, one file)

### Memory safety / undefined behaviour
| # | Problem | Where |
|---|---|---|
| 2.1 | `WSAStartup(0x0202, &mut mem::zeroed())` passes a pointer to a **1-byte** `c_void` temporary; WinSock writes the ~400-byte `WSADATA` into it - a stack buffer overflow on every probe. | `main.rs:2642` |
| 2.2 | Uniscribe structs have the wrong layout: `SCRIPT_ANALYSIS` is 6 bytes (real: 4), so `SCRIPT_ITEM` is 12 bytes (real: 8) - every item after the first is read from the wrong offset. | `main.rs:1180-1212` |
| 2.3 | `ScriptShape`/`ScriptPlace`/`ScriptTextOut` get `us.cache` (a NULL `SCRIPT_CACHE`) where the API wants a `SCRIPT_CACHE*`. | `main.rs:1375,1395,1433` |
| 2.4 | Uniscribe is resolved "by ordinal 1-4" on the false premise that usp10 exports only by ordinal; ordinals 1-4 are unrelated functions. | `main.rs:1215,1276-1286` |
| 2.5 | `make_junction` calls `CreateProcessW` with the command line as `lpApplicationName` and a **NULL** `lpProcessInformation` (required) - an access violation or a silent failure; also leaks handles. | `main.rs:636-649`, `2993-3004` |
| 2.6 | `mklink /J \" {}\" \" {}\"` puts a space inside the quotes, so the junction paths are wrong even when the call works. | `main.rs:631` |
| 2.7 | The UI state is a global `Mutex`; `ui_action` calls `DestroyWindow` (synchronous re-entry into the window procedure) **while holding the lock**; any re-entrant handler that locks deadlocks. | `main.rs:2557-2559`, `2401-2404` |

### Hangs and wrong behaviour
| # | Problem | Where |
|---|---|---|
| 2.8 | The address loop in `host_reachable` never advances past the second address (`addr = (*res).ai_next...` every time): with 2+ addresses and no answer it **loops forever** - the "probe froze under Wine" bug, which 0.1.13 only hid with a timeout thread. | `main.rs:2698-2703` |
| 2.9 | The "TLS probe" sends an 11-byte ClientHello that announces 47 bytes, so a correct server waits for the rest and the probe times out; `timeout_ms/1000` rounds sub-second timeouts to 0. | `main.rs:2669-2689` |
| 2.10 | `SendMessageW(WM_SETTEXT)` to the engine window every 2 s: when the game hangs, the **launcher hangs with it**. | `main.rs:3433-3436` |
| 2.11 | A hung game window is **hidden** (`ShowWindow(SW_HIDE)`) - the player loses the window and the launcher waits up to 12 h. | `main.rs:3385-3389` |
| 2.12 | The game window is found by title ("Fruitcraft", "Corona", ...) instead of by process - any window with that title matches. | `main.rs:577-592` |
| 2.13 | The engine gets `CREATE_NO_WINDOW` and an environment block without `CREATE_UNICODE_ENVIRONMENT` (the variable never reached the game - fixed only in the unpublished 0.1.13 source). | `main.rs:3265-3276` |
| 2.14 | The MessageBox CBT hook relabels button id `0` as "OK" and id `1` (which **is** OK) as "لغو" (Cancel): the OK button of every alert read "Cancel". It also never unhooks itself while the box is open. | `main.rs:2614` |
| 2.15 | Persian shaper tables are wrong for many letters: isolated `ن` uses the initial form, final `ن` uses medial, `ی`/`ي` isolated/initial mixed up, `ه` initial = isolated, `ئ` isolated = initial, `ٱ` mapped to a `ه` form; no lam-alef ligature. | `main.rs:1042-1092` |
| 2.16 | "Create profile" when all 4 exist silently overwrites profile 4 (`unwrap_or(3)`). | `main.rs:2407` |
| 2.17 | On Windows all four profiles share one engine sandbox and one device id: the profiles are only names. | `main.rs:3150-3204` |
| 2.18 | Status window "white fill" draws a single space and fills nothing; window class re-registered per call. | `main.rs:376-378` |
| 2.19 | Hover is never cleared when the mouse leaves; name buffer limited to 128 UTF-16 units without an edit limit. | `main.rs:2512-2525`, `2339` |
| 2.20 | Dead features still shipped: legacy engine path with junctions/`APPDATA` redirection, MOTW stripping, folder picker, message-box picker, `winelinux/` self-restart, `7za.exe`. | throughout |
| 2.21 | Launcher writes its log only next to the exe; in a read-only folder nothing is logged. | `main.rs:345-355` |
| 2.22 | Version strings disagree: header says 0.1.12, Cargo.toml 0.1.12, release 0.1.13. | `main.rs:2`, `Cargo.toml` |

## 3. Linux launcher (`linux/fruitcraft.py`, release v0.1.13)

| # | Problem |
|---|---|
| 3.1 | Server probe (up to 12 s) and first-run `wineboot` (up to **15 min**) run on the Tk thread: the window freezes and the "preparing Wine" label is never even painted. |
| 3.2 | `server_reachable` leaks the socket when the TLS handshake fails. |
| 3.3 | Auto mode always prefers the global server when it answers - an Iranian player without VPN silently lands on the wrong server (different accounts). |
| 3.4 | "Create profile" writes into the *selected* slot (Windows: first free slot); card names are not refreshed after create/rename. |
| 3.5 | Left/Right arrows move the selection against the RTL layout. |
| 3.6 | Server-button images are appended to a list on every click (memory grows). |
| 3.7 | Profile names typed in Persian are drawn by Tk without shaping (disjoint, left-to-right). |
| 3.8 | Error dialogs use `tkinter.messagebox` with English text. |
| 3.9 | `FRUITCRAFT_LOGDIR` is not passed: the engine log lands in the game data folder. |
| 3.10 | The dependency check misses `python3-pil.imagetk` (Debian/Ubuntu split `ImageTk` into its own package): `ImportError` on a clean system. |
| 3.11 | `xdotool search --name "Corona Shell"` renames any matching window, retried 40 times. |

## 4. Lua bootstrap (`game/data/main.lua`, release v0.1.13)

| # | Problem |
|---|---|
| 4.1 | A debug `print("PROBE content ...")` was left on line 1. |
| 4.2 | Error handler registered on `runtime` (lowercase, nil) instead of `Runtime`: runtime errors were **never** logged or shown. |
| 4.3 | `os.exit(1)` right after `native.showAlert`: the "files missing" alert is never visible. |
| 4.4 | Unset `FRUITCRAFT_SERVER` forces the Iranian server (overrides the game's own choice instead of keeping it). |
| 4.5 | The network alert always says `iran.fruitcraft.ir`, also on the global server; a `nil` listener would crash the wrapper. |
| 4.6 | Preload block registers `plugin_*` names the game never requires; three duplicate sets of plugin stubs shipped (`plugin/`, `Plugins/`, root `plugin_*.lua`). |
| 4.7 | Two log files written (early log in the data folder + engine log); no size limit. |
| 4.8 | `game/main.lua` and `game/data/main.lua` were two diverging copies of the bootstrap. |

## 5. Repository hygiene and docs

| # | Problem |
|---|---|
| 5.1 | Eight release zips (~380 MB) committed into git (`.git` is 181 MB). |
| 5.2 | No `.gitignore`. |
| 5.3 | Dead C launcher (`launcher/FruitcraftLauncher.c`) with its own outdated `BUILD.md`. |
| 5.4 | README layout section describes files that do not exist; `game/README.txt` and `linux/README.txt` describe v0.1.10/v0.1.12. |
| 5.5 | Duplicate screenshots (`lin7.png` = `linux-launcher-v013.png`) and test crops in `docs/shots`. |

All of the above are addressed in v0.2.0 - see CHANGELOG.md.
