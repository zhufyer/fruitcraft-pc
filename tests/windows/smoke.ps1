<#
  End-to-end test of the Windows release on a CI runner (no GPU: the launcher
  must pick the software OpenGL engine by itself):

    smoke.ps1 -Setup fruitcraft-vX-setup.exe -Out out [-Version X.Y.Z]

   1. silent install into a test folder, check files + uninstall entry,
      silent uninstall, check everything is gone
   2. setup window: welcome / options pages, install with Enter (default
      folder), installing + finish pages, shortcuts, "launch now"
   3. launcher: intro (ZHUFYER PLAY title, held longer for the screenshot),
      home / account / settings (general + debug) / info tabs; the debug
      console is off by default
   4. Play: the game window must be borderless (no WS_CAPTION), carry an
      icon and reach Scenes.ChooseDeck (tutorial taps); F11 -> large window
   5. back in the launcher: account card from the game's own data
      (profile-snapshot.json: name, level, recovery code, achievements,
      heroes / cards tabs), a second profile (Ctrl+N) plays as a separate
      account (own save folder + device id)
   5b. more than 8 profiles (10), debug mode on through debug.config: the
      debug console opens with the game and shows its requests
   5c. a 1024 x 768 screen: the launcher fits
   5d. auto-update against a local fake manifest (http://127.0.0.1:8765/latest.json):
      at start "up to date"; then a newer test build (-UpdateSetup, same
      package + update-test-build.txt): dialog, a dead first mirror falls back
      to the second, a wrong SHA-256 is refused, the right one installs
      silently into the same folder, the launcher comes back, profiles /
      saves / debug.config are kept
   6. uninstall through the registered QuietUninstallString
  Screenshots: <Out>/v<Version>-*.png; results: <Out>/results.txt (PASS/FAIL lines).
#>
param(
  [Parameter(Mandatory)] [string] $Setup,
  [Parameter(Mandatory)] [string] $Out,
  [string] $Version = "0.2.2",
  [string] $UpdateSetup = ""
)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class W {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static string Text(IntPtr h) { var s = new StringBuilder(1024); GetWindowText(h, s, 1024); return s.ToString(); }
  public static string Cls(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  public static List<IntPtr> Top(uint pid) {
    var r = new List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) r.Add(h); return true; }, IntPtr.Zero);
    return r;
  }
  public static IntPtr Icon(IntPtr h) {
    IntPtr r; SendMessageTimeout(h, 0x007F, (IntPtr)1, IntPtr.Zero, 2, 2000, out r); return r;
  }
  public static void Click(int x, int y) {
    SetCursorPos(x, y);
    System.Threading.Thread.Sleep(80);
    mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(120);
    mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
  }
}
"@

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Setup = (Resolve-Path $Setup).Path
$results = Join-Path $Out "results.txt"
$clock = [System.Diagnostics.Stopwatch]::StartNew()
$ws = New-Object -ComObject WScript.Shell
$failed = 0
function Note($msg) {
  $line = "{0:000.0}s {1}" -f $clock.Elapsed.TotalSeconds, $msg
  Add-Content -Path (Join-Path $Out "events.txt") -Value $line -Encoding utf8
  Write-Host $line
}
function Check($ok, $what) {
  $tag = $(if ($ok) { "PASS" } else { "FAIL" })
  if (-not $ok) { $script:failed++ }
  Add-Content -Path $results -Value "$tag $what" -Encoding utf8
  Note "$tag $what"
}
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $Out "v$Version-$name.png"))
  $g.Dispose(); $bmp.Dispose()
  Note "shot $name"
}
function Main-Window($procId) {
  $all = [W]::Top([uint32]$procId)
  foreach ($h in $all) { if ([W]::Cls($h) -eq "FruitcraftPcLauncher") { return $h } }
  foreach ($h in $all) { if ([W]::Cls($h) -ne "#32770" -and [W]::Cls($h) -ne "FruitcraftDebugConsole") { return $h } }
  return [IntPtr]::Zero
}
function Console-Window($procId) {
  foreach ($h in [W]::Top([uint32]$procId)) { if ([W]::Cls($h) -eq "FruitcraftDebugConsole") { return $h } }
  return [IntPtr]::Zero
}
function Front($p) {
  $h = Main-Window $p.Id
  if ($h -ne [IntPtr]::Zero) { [void][W]::SetForegroundWindow($h) }
  [void]$ws.AppActivate($p.Id)
  Start-Sleep -Milliseconds 400
}
function Keys($p, $keys) { Front $p; $ws.SendKeys($keys); Note "keys $keys"; Start-Sleep -Milliseconds 600 }
function Wait-Until($seconds, [scriptblock] $cond) {
  $end = $clock.Elapsed.TotalSeconds + $seconds
  while ($clock.Elapsed.TotalSeconds -lt $end) { if (& $cond) { return $true }; Start-Sleep -Milliseconds 500 }
  return $false
}
function Rect-Text($h) {
  $r = New-Object W+RECT; [void][W]::GetWindowRect($h, [ref]$r)
  return "{0},{1} {2}x{3}" -f $r.L, $r.T, ($r.R - $r.L), ($r.B - $r.T)
}
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\FruitcraftPC"
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Note "screen $($screen.Width)x$($screen.Height)"
# the launcher inherits this through setup -> launcher -> engine: scene tracer on
$env:FRUITCRAFT_DEBUG = "1"
# hold the intro title long enough for a screenshot
$env:FRUITCRAFT_INTRO_HOLD_MS = "6000"

# auto-update: a local manifest server (the launcher must not see the real site here)
$updDir = "C:\fc-update"
New-Item -ItemType Directory -Force $updDir | Out-Null
$updPort = 8765
$env:FRUITCRAFT_UPDATE_URL = "http://127.0.0.1:$updPort/latest.json"
function Write-Manifest($ver, $setupFile, $sha, $size, $primary, $fallback) {
  $m = [ordered]@{
    version = $ver; channel = "test"; published_at = "2026-12-24T00:00:00Z"
    notes_fa = "بیلد آزمایشی به‌روزرسانی خودکار`nنصب بی‌صدا در همان پوشه`nپروفایل‌ها و ذخیره‌ها می‌مانند"
    windows = [ordered]@{ setup_url = $primary; setup_fallback_url = $fallback; sha256 = $sha; size = $size }
  }
  [IO.File]::WriteAllText("$updDir\latest.json", ($m | ConvertTo-Json -Depth 4), (New-Object System.Text.UTF8Encoding $false))
  Note "manifest: version $ver, setup $primary | $fallback, sha256 $sha, $size bytes"
}
Write-Manifest $Version "" ("0" * 64) 1 "https://127.0.0.1/none.exe" ""
$httpd = Start-Process -FilePath "python" -ArgumentList "-m", "http.server", "$updPort", "--bind", "127.0.0.1", "--directory", $updDir -WindowStyle Hidden -PassThru
Start-Sleep 2
try { $probe = Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$updPort/latest.json" -TimeoutSec 10; Note "manifest server up ($($probe.StatusCode))" } catch { Note "manifest server: $_" }

# crashes must not wait on a Windows Error Reporting dialog
New-Item -Path "HKCU:\Software\Microsoft\Windows\Windows Error Reporting" -Force | Out-Null
Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\Windows Error Reporting" -Name DontShowUI -Value 1 -Type DWord
function Crash-Report($what) {
  $ev = Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000, 1001, 1026 } -MaxEvents 6 -ErrorAction SilentlyContinue
  foreach ($e in $ev) { Note ("[{0}] event {1} {2}: {3}" -f $what, $e.Id, $e.TimeCreated, ($e.Message -replace "\s+", " ")) }
}

# ------------------------------------------------------------------ 0. the programs start at all
$zip = Get-ChildItem (Split-Path $Setup) -Filter '*-windows.zip' | Select-Object -First 1
if ($zip) {
  $zdir = "C:\fc-zip-test"
  Expand-Archive $zip.FullName -DestinationPath $zdir -Force
  $z = Start-Process -FilePath "$zdir\Fruitcraft\Fruitcraft.exe" -ArgumentList "--no-intro" -PassThru
  $up = Wait-Until 15 { $z.HasExited -or ((Main-Window $z.Id) -ne [IntPtr]::Zero) }
  Start-Sleep 2
  Check (-not $z.HasExited -and (Main-Window $z.Id) -ne [IntPtr]::Zero) "launcher from the zip starts and shows its window (exit: $(if ($z.HasExited) { $z.ExitCode } else { 'running' }))"
  if ($z.HasExited) { Crash-Report "zip launcher" } else { Shot "zip-launcher"; Stop-Process -Id $z.Id -Force }
  Get-Content "$zdir\Fruitcraft\fruitcraft.log" -ErrorAction SilentlyContinue | Select-Object -Last 15 | ForEach-Object { Note "zip launcher log: $_" }
  Remove-Item -Recurse -Force $zdir -ErrorAction SilentlyContinue
}

# ------------------------------------------------------------------ 1. silent
$silentDir = "C:\fc-silent-test"
$p = Start-Process -FilePath $Setup -ArgumentList "--silent", "--dir", $silentDir, "--no-shortcuts" -PassThru
[void](Wait-Until 240 { $p.HasExited })
Check ($p.HasExited -and $p.ExitCode -eq 0) "silent install exit code 0 (got $($p.ExitCode))"
if ($p.ExitCode -ne 0) { Crash-Report "silent install" }
Check (Test-Path "$silentDir\Fruitcraft.exe") "silent install: Fruitcraft.exe"
Check (Test-Path "$silentDir\engine\Corona.Shell.exe") "silent install: engine"
Check (Test-Path "$silentDir\data\main.lu") "silent install: game data"
Check (Test-Path "$silentDir\uninstall.exe") "silent install: uninstall.exe"
Check (Test-Path $key) "silent install: uninstall entry in HKCU"
$entry = Get-ItemProperty $key -ErrorAction SilentlyContinue
Note "uninstall entry: $($entry.DisplayName) $($entry.DisplayVersion) | $($entry.QuietUninstallString)"
Check ($entry.DisplayVersion -eq $Version) "uninstall entry version $Version"
$count = (Get-ChildItem -Recurse -File $silentDir).Count
Note "silent install: $count files"
if (Test-Path "$silentDir\uninstall.exe") {
  $p = Start-Process -FilePath "$silentDir\uninstall.exe" -ArgumentList "--uninstall", "--silent" -PassThru
  [void](Wait-Until 120 { $p.HasExited })
  Check ($p.HasExited -and $p.ExitCode -eq 0) "silent uninstall exit code 0 (got $($p.ExitCode))"
} else {
  Check $false "silent uninstall: uninstall.exe missing"
}
[void](Wait-Until 15 { -not (Test-Path $silentDir) })
Check (-not (Test-Path $silentDir)) "silent uninstall removed the folder"
Check (-not (Test-Path $key)) "silent uninstall removed the uninstall entry"

# ------------------------------------------------------------------ 2. setup window
$p = Start-Process -FilePath $Setup -PassThru
Start-Sleep 5
Front $p
Shot "installer-1-welcome"
Keys $p "{ESC}"
[void](Wait-Until 10 { $p.HasExited })
Check $p.HasExited "Esc closes the setup window"

$p = Start-Process -FilePath $Setup -ArgumentList "--page", "options" -PassThru
Start-Sleep 5
Front $p
Shot "installer-2-options"
Keys $p "{ESC}"
[void](Wait-Until 10 { $p.HasExited })

$installDir = Join-Path $env:LOCALAPPDATA "Programs\Fruitcraft PC"
$p = Start-Process -FilePath $Setup -PassThru
Start-Sleep 5
Keys $p "{ENTER}"
Start-Sleep -Milliseconds 1200
Shot "installer-3-installing"
$done = Wait-Until 180 { (Test-Path "$installDir\install-manifest.txt") -and (Test-Path $key) }
Start-Sleep 4
Shot "installer-4-finish"
Check $done "setup window installed into $installDir"
$desktop = [Environment]::GetFolderPath("Desktop")
$programs = [Environment]::GetFolderPath("Programs")
Check (Test-Path "$desktop\Fruitcraft.lnk") "desktop shortcut"
Check (Test-Path "$programs\Fruitcraft.lnk") "start menu shortcut"
# finish page: Enter = "پایان" with "launch now" ticked
Keys $p "{ENTER}"
$ok = Wait-Until 20 { Get-Process Fruitcraft -ErrorAction SilentlyContinue }
Check $ok "finish page started the launcher"
$launcher = Get-Process Fruitcraft -ErrorAction SilentlyContinue | Select-Object -First 1

# ------------------------------------------------------------------ 3. launcher
$debugLog = Join-Path $installDir "fruitcraft-debug.log"
if ($launcher) {
  [void](Wait-Until 10 { (Main-Window $launcher.Id) -ne [IntPtr]::Zero })
  Start-Sleep -Milliseconds 1800
  Shot "splash"
  $lh = Main-Window $launcher.Id
  Note "launcher window '$([W]::Text($lh))' $(Rect-Text $lh) style 0x$('{0:X8}' -f [W]::GetWindowLong($lh, -16))"
  Check (([W]::GetWindowLong($lh, -16) -band 0x00C00000) -eq 0) "launcher window is borderless"
  Check ((Console-Window $launcher.Id) -eq [IntPtr]::Zero) "debug console is off by default (no console window)"
  Check (Test-Path "$installDir\debug.config") "debug.config shipped next to the launcher"
  $cfg = Get-Content "$installDir\debug.config" -Raw -Encoding utf8
  Check ($cfg -match "(?m)^enabled = 0") "debug.config: debug mode off by default"
  Start-Sleep 7   # the intro ends (0.45 s + 6 s hold + 0.9 s)
  $ll = Get-Content "$installDir\fruitcraft.log" -Encoding utf8 -ErrorAction SilentlyContinue
  $upLine = $ll | Select-String -SimpleMatch "update: up to date" | Select-Object -Last 1
  Note "launcher update check: $(($ll | Select-String -SimpleMatch 'update:' | Select-Object -Last 3) -join ' / ')"
  Check ($null -ne $upLine) "auto-update: checked the manifest at start (same version: up to date, no dialog)"
  Front $launcher
  Shot "launcher-1-home"
  Keys $launcher "^{TAB}"
  Shot "launcher-2-account"
  Keys $launcher "^{TAB}"
  Shot "launcher-3-settings"
  Keys $launcher "2"
  Shot "launcher-4-debug-settings"
  Keys $launcher "1"
  Keys $launcher "^{TAB}"
  Shot "launcher-5-info"
  Keys $launcher "^{TAB}"
}

# ------------------------------------------------------------------ 4. game
# Closes the game the way a player does (WM_CLOSE, i.e. Alt+F4); killing it
# would look like a crash to the launcher (early non-zero exit -> error box).
function Close-Game($eng, $tag) {
  if (-not $eng -or $eng.HasExited) { return }
  $eng.Refresh()
  [void]$eng.CloseMainWindow()
  if (-not (Wait-Until 15 { $eng.HasExited })) { Note "[$tag] game ignored WM_CLOSE, killing it"; Stop-Process -Id $eng.Id -Force }
  Start-Sleep 4
  # an error box from the launcher would swallow the next keys: report and close it
  foreach ($h in [W]::Top([uint32]$launcher.Id)) {
    if ([W]::Cls($h) -eq "#32770") {
      Note "[$tag] launcher message box after the game: '$([W]::Text($h))'"
      Shot "$tag-msgbox"
      [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 300; $ws.SendKeys("{ENTER}"); Start-Sleep 1
    }
  }
  Note "[$tag] game closed (exit $($eng.ExitCode))"
}
function Play-Until-ChooseDeck($tag, $profileId) {
  $log = Join-Path $installDir "fruitcraft-engine.log"
  $before = $(if (Test-Path $log) { (Get-Content $log -Encoding utf8).Count } else { 0 })
  Keys $launcher "{ENTER}"
  $ok = Wait-Until 90 { Get-Process Corona.Shell -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } }
  Check $ok "[$tag] game window appeared"
  $eng = Get-Process Corona.Shell -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $eng) { return $null }
  Start-Sleep 6
  $gh = Main-Window $eng.Id
  $style = [W]::GetWindowLong($gh, -16)
  Note "[$tag] game window '$([W]::Text($gh))' $(Rect-Text $gh) style 0x$('{0:X8}' -f $style)"
  Check (($style -band 0x00C00000) -eq 0) "[$tag] game window has no title bar (WS_CAPTION off)"
  Check (($style -band 0x00040000) -eq 0) "[$tag] game window has no sizing frame"
  Check ([W]::Icon($gh) -ne [IntPtr]::Zero) "[$tag] game window carries an icon (WM_GETICON)"
  Check ([W]::Text($gh) -eq "Fruitcraft") "[$tag] game window title"
  Shot "$tag-1-start"
  $seen = $false
  $reached = "-"
  $deadline = $clock.Elapsed.TotalSeconds + 240
  $nextTap = $clock.Elapsed.TotalSeconds + 14
  while ($clock.Elapsed.TotalSeconds -lt $deadline) {
    Start-Sleep -Milliseconds 700
    if ($eng.HasExited) { Note "[$tag] engine exited"; break }
    $lines = $(if (Test-Path $log) { Get-Content $log -Encoding utf8 | Select-Object -Skip $before } else { @() })
    # a new account plays the tutorial up to ChooseDeck; an account the server
    # already knows (profile 1 keeps the engine's own device id) opens on Home
    # (the 1 s scene poll, or the bootstrap's gotoScene hook: "[snapshot] scene Scenes.X")
    $hit = $lines | Select-String -Pattern "(?:scene=| scene )Scenes\.(ChooseDeck|Home)[ :]" | Select-Object -First 1
    if ($hit) { $seen = $true; $reached = $hit.Matches[0].Groups[1].Value; break }
    if ($clock.Elapsed.TotalSeconds -ge $nextTap) {
      # tutorial story: tap the middle of the 512x320 content area
      $gh = Main-Window $eng.Id
      $c = New-Object W+RECT; [void][W]::GetClientRect($gh, [ref]$c)
      $pt = New-Object W+POINT; [void][W]::ClientToScreen($gh, [ref]$pt)
      $scale = [Math]::Min($c.R / 512.0, $c.B / 320.0)
      $x = [int]($pt.X + ($c.R - 512 * $scale) / 2 + 256 * $scale); $y = [int]($pt.Y + ($c.B - 320 * $scale) / 2 + 200 * $scale)
      [void][W]::SetForegroundWindow($gh); Start-Sleep -Milliseconds 150
      [W]::Click($x, $y)
      $nextTap = $clock.Elapsed.TotalSeconds + 5
    }
  }
  Check $seen "[$tag] game reached its menu (Scenes.$reached)"
  Start-Sleep 6
  Shot "$tag-2-menu"
  return $eng
}

$eng = $null
if ($launcher) { $eng = Play-Until-ChooseDeck "game" 1 }
if ($eng -and -not $eng.HasExited) {
  $gh = Main-Window $eng.Id
  $full = Rect-Text $gh
  [void][W]::SetForegroundWindow($gh); Start-Sleep -Milliseconds 300
  $ws.SendKeys("{F11}")
  Start-Sleep 4
  $win = Rect-Text $gh
  Note "F11: $full -> $win"
  Check ($full -ne $win) "F11 switches between full screen and the large window"
  Shot "game-3-windowed-f11"
  Close-Game $eng "game"
}

# ------------------------------------------------------------------ 5. accounts
$settingsDir = Join-Path $env:APPDATA "Fruitcraft"
$info1 = Get-Content "$settingsDir\profiles\p1\game.txt" -ErrorAction SilentlyContinue
Note "profile 1 game.txt: $($info1 -join ' | ')"
Check ($info1 -match "^device=") "profile 1: the game reported its save folder and device id"
$folder1 = ($info1 | Where-Object { $_ -like "folder=*" }) -replace "^folder=", ""
if ($folder1 -and (Test-Path "$folder1\settings.txt")) {
  $s = Get-Content "$folder1\settings.txt" -Raw
  Check ($s -match '"restoreKey"') "profile 1: settings.txt holds a restoreKey"
}
Check (-not (Test-Path $debugLog)) "debug mode off: no debug stream was written"
$snap1 = $(if ($folder1) { Join-Path $folder1 "profile-snapshot.json" } else { "" })
if ($snap1 -and (Test-Path $snap1)) {
  Copy-Item $snap1 (Join-Path $Out "profile1-snapshot.json")
  $j = Get-Content $snap1 -Raw -Encoding utf8 | ConvertFrom-Json
  Note ("profile 1 snapshot: name='{0}' temp={1} level={2} xp={3} gold={4} restore_key={5} achievements={6}/{7} cards={8} ({9} kinds) heroes={10} synced={11}" -f `
    $j.player.name, $j.player.name_is_temporary, $j.player.level, $j.player.xp, $j.player.gold, [bool]$j.restore_key,
    $j.achievements.unlocked, $j.achievements.total, $j.cards_total, @($j.cards).Count, @($j.heroes).Count, $j.synced_at_text)
  Check $true "profile 1: the game's own data was captured (profile-snapshot.json)"
  Note ("profile 1 avatar: player.avatar_id={0} avatar.id={1} avatar.image='{2}' source='{3}'" -f $j.player.avatar_id, $j.avatar.id, $j.avatar.image, $j.avatar.source)
  $eng = Get-Content (Join-Path $installDir "fruitcraft-engine.log") -Encoding utf8 -ErrorAction SilentlyContinue
  ($eng | Select-String -Pattern "avatar_id|avatar=" | Select-Object -First 4) | ForEach-Object { Note "engine log: $_" }
  Check ($null -ne $j.avatar.image -and "$($j.avatar.image)" -like "*Avatars/Avatar*.png") "profile 1: avatar from the game (mainPlayer.avatar, player/load avatar_id): $($j.avatar.image)"
  $avFile = Join-Path "$installDir\data" ("$($j.avatar.image)" -replace "/", "\")
  $avHi = $avFile -replace "\.png$", "@2x.png"
  Check ((Test-Path $avFile) -or (Test-Path $avHi)) "profile 1: the avatar picture is the game's own asset (data\$($j.avatar.image))"
  if (Test-Path $avHi) { Copy-Item $avHi (Join-Path $Out "avatar-profile1.png") } elseif (Test-Path $avFile) { Copy-Item $avFile (Join-Path $Out "avatar-profile1.png") }
} else {
  Check $false "profile 1: profile-snapshot.json written by the bootstrap"
}
if ($launcher -and -not $launcher.HasExited) {
  Front $launcher
  Keys $launcher "^{TAB}"
  Shot "launcher-6-account-card-heroes"
  $ll = Get-Content "$installDir\fruitcraft.log" -Encoding utf8 -ErrorAction SilentlyContinue
  $avLine = $ll | Select-String -Pattern "avatar: profile 1 " | Select-Object -Last 1
  Note "launcher avatar line: $avLine"
  Check ($null -ne $avLine -and "$avLine" -match "game asset found") "launcher shows the game's avatar as profile 1's picture (sidebar, account card)"
  Keys $launcher "2"
  Shot "launcher-7-account-cards"
  Keys $launcher "3"
  Shot "launcher-8-account-manage"
  Keys $launcher "1"
  Keys $launcher "^n"
  Shot "launcher-9-new-profile"
  Keys $launcher "{ENTER}"   # saves the name (focus is in the name box)
  Keys $launcher "^{TAB}"
  Keys $launcher "^{TAB}"
  Keys $launcher "^{TAB}"
  $eng2 = Play-Until-ChooseDeck "game-profile2" 2
  Close-Game $eng2 "game-profile2"
  $info2 = Get-Content "$settingsDir\profiles\p2\game.txt" -ErrorAction SilentlyContinue
  Note "profile 2 game.txt: $($info2 -join ' | ')"
  $dev1 = ($info1 | Where-Object { $_ -like "device=*" })
  $dev2 = ($info2 | Where-Object { $_ -like "device=*" })
  Check ($info2 -match "fruitcraft-profile-2") "profile 2 has its own save folder"
  Check ($dev1 -and $dev2 -and ($dev1 -ne $dev2)) "profile 2 has its own device id ($dev1 / $dev2)"
  Front $launcher
  Shot "launcher-10-profile2"

  # ---------------------------------------------------------------- 5b. 10 profiles + debug mode
  for ($i = 3; $i -le 10; $i++) {
    Keys $launcher "^n"
    Keys $launcher "{ENTER}"
  }
  $ids = @(Get-ChildItem "$settingsDir\profiles" -Directory | Where-Object { Test-Path "$($_.FullName)\profile.txt" })
  Note "profiles on disk: $($ids.Count) ($(($ids | ForEach-Object Name) -join ','))"
  Check ($ids.Count -ge 10) "more than 8 profiles: $($ids.Count) created"
  Front $launcher
  Shot "launcher-11-ten-profiles"
  $cfg = Get-Content "$installDir\debug.config" -Raw -Encoding utf8
  $cfg = $cfg -replace "(?m)^enabled = 0", "enabled = 1" -replace "(?m)^network_bodies = 0", "network_bodies = 1"
  [IO.File]::WriteAllText("$installDir\debug.config", $cfg, (New-Object System.Text.UTF8Encoding $false))
  Keys $launcher "^{TAB}"   # account -> settings
  Keys $launcher "2"
  Shot "launcher-12-debug-settings-on"
  Keys $launcher "1"
  Keys $launcher "^{TAB}"
  Keys $launcher "^{TAB}"
  $eng3 = Play-Until-ChooseDeck "game-debug" 10
  $ch = Console-Window $launcher.Id
  Note "debug console window: $ch $(if ($ch -ne [IntPtr]::Zero) { Rect-Text $ch })"
  Check ($ch -ne [IntPtr]::Zero) "debug mode on: the debug console opened with the game"
  if ($ch -ne [IntPtr]::Zero) { [void][W]::SetForegroundWindow($ch); Start-Sleep 2; Shot "debug-console" }
  $dl = $(if (Test-Path $debugLog) { Get-Content $debugLog -Encoding utf8 } else { @() })
  Note "debug stream: $($dl.Count) lines; NET> $(@($dl | Select-String -SimpleMatch '|NET>|').Count), NET< $(@($dl | Select-String -SimpleMatch '|NET<|').Count), SCENE $(@($dl | Select-String -SimpleMatch '|SCENE|').Count), VAL $(@($dl | Select-String -SimpleMatch '|VAL|').Count)"
  Check (@($dl | Select-String -SimpleMatch '|NET>|').Count -gt 0) "debug stream has the game's requests"
  Check (@($dl | Select-String -SimpleMatch '|NET<|').Count -gt 0) "debug stream has the server's responses"
  if (Test-Path $debugLog) { Copy-Item $debugLog $Out }
  Close-Game $eng3 "game-debug"
  Front $launcher
  Keys $launcher "^{TAB}"
  Shot "launcher-13-account-after-debug-run"
  Stop-Process -Id $launcher.Id -Force -ErrorAction SilentlyContinue
  $cw = Get-Process Fruitcraft -ErrorAction SilentlyContinue
  if ($cw) { $cw | Stop-Process -Force }
}

# ------------------------------------------------------------------ 5c. small screen
try {
  Set-DisplayResolution -Width 1024 -Height 768 -Force -ErrorAction Stop
  Start-Sleep 3
  $small = [System.Windows.Forms.Screen]::PrimaryScreen
  Note "screen now $($small.Bounds.Width)x$($small.Bounds.Height), work area $($small.WorkingArea.Width)x$($small.WorkingArea.Height)"
  $l2 = Start-Process -FilePath "$installDir\Fruitcraft.exe" -ArgumentList "--no-intro" -PassThru
  [void](Wait-Until 15 { (Main-Window $l2.Id) -ne [IntPtr]::Zero })
  Start-Sleep 3
  $h2 = Main-Window $l2.Id
  $r2 = New-Object W+RECT; [void][W]::GetWindowRect($h2, [ref]$r2)
  Note "launcher on the small screen: $(Rect-Text $h2)"
  $wa = $small.WorkingArea
  Check ($r2.L -ge $wa.Left -and $r2.T -ge $wa.Top -and $r2.R -le $wa.Right -and $r2.B -le $wa.Bottom) "launcher fits a 1024x768 screen"
  Shot "launcher-14-1024x768"
  Stop-Process -Id $l2.Id -Force -ErrorAction SilentlyContinue
  Set-DisplayResolution -Width 1920 -Height 1080 -Force -ErrorAction SilentlyContinue
} catch {
  Note "small screen test skipped: $_"
}
Get-ChildItem $settingsDir -Recurse -ErrorAction SilentlyContinue | ForEach-Object { "{0,8} {1}" -f $_.Length, $_.FullName } |
  Set-Content (Join-Path $Out "launcher-settings-files.txt")
Copy-Item "$installDir\*.log" $Out -ErrorAction SilentlyContinue

# ------------------------------------------------------------------ 5d. auto-update
$script:logMark = 0
function Launcher-Log() {
  # only the lines written since the last Mark-Log (the log is append-only)
  $all = @(Get-Content "$installDir\fruitcraft.log" -Encoding utf8 -ErrorAction SilentlyContinue)
  if ($all.Count -lt $script:logMark) { $script:logMark = 0 }
  return $all | Select-Object -Skip $script:logMark
}
function Mark-Log() { $script:logMark = @(Get-Content "$installDir\fruitcraft.log" -Encoding utf8 -ErrorAction SilentlyContinue).Count }
if ($UpdateSetup -and (Test-Path $UpdateSetup) -and (Test-Path "$installDir\Fruitcraft.exe")) {
  Get-Process Fruitcraft -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 2
  $tname = Split-Path $UpdateSetup -Leaf
  Copy-Item $UpdateSetup "$updDir\$tname"
  $tsize = (Get-Item "$updDir\$tname").Length
  $tsha = (Get-FileHash "$updDir\$tname" -Algorithm SHA256).Hash.ToLower()
  $dead = "http://127.0.0.1:1/$tname"            # nothing listens: the first mirror fails
  $good = "http://127.0.0.1:$updPort/$tname"
  $profilesBefore = @(Get-ChildItem "$env:APPDATA\Fruitcraft\profiles" -Directory | Where-Object { Test-Path "$($_.FullName)\profile.txt" }).Count
  $cfgBefore = Get-Content "$installDir\debug.config" -Raw -Encoding utf8
  Check (-not (Test-Path "$installDir\update-test-build.txt")) "update: the installed build is the release build (no test marker yet)"

  # a) wrong SHA-256: downloaded, refused, nothing installed
  Write-Manifest "0.2.99" $tname ("ab" * 32) $tsize $good $good
  Mark-Log
  $lu = Start-Process -FilePath "$installDir\Fruitcraft.exe" -ArgumentList "--no-intro" -PassThru
  [void](Wait-Until 20 { (Main-Window $lu.Id) -ne [IntPtr]::Zero })
  $dlg = Wait-Until 20 { (Launcher-Log | Select-String -SimpleMatch "update: dialog shown") }
  Check $dlg "update: a newer version in the manifest opens the update dialog"
  Front $lu
  Shot "update-1-dialog"
  Keys $lu "{ENTER}"
  $mis = Wait-Until 120 { (Launcher-Log | Select-String -SimpleMatch "SHA-256 mismatch") }
  Start-Sleep 2
  Front $lu
  Shot "update-2-sha256-refused"
  Check ($mis -and -not $lu.HasExited) "update: a file with the wrong SHA-256 is refused (launcher stays, nothing runs)"
  Check (-not (Test-Path "$installDir\update-test-build.txt")) "update: nothing installed after the refused download"
  Keys $lu "{ESC}"
  Stop-Process -Id $lu.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep 2

  # b) the right file, first mirror dead -> second mirror, silent setup, relaunch
  Write-Manifest "0.2.99" $tname $tsha $tsize $dead $good
  Remove-Item "$env:TEMP\FruitcraftUpdate\setup.log" -ErrorAction SilentlyContinue
  Mark-Log
  $lu = Start-Process -FilePath "$installDir\Fruitcraft.exe" -ArgumentList "--no-intro" -PassThru
  [void](Wait-Until 20 { (Main-Window $lu.Id) -ne [IntPtr]::Zero })
  [void](Wait-Until 20 { (Launcher-Log | Select-String -SimpleMatch "update: dialog shown") })
  Front $lu
  Keys $lu "{ENTER}"
  Start-Sleep -Milliseconds 700
  Shot "update-3-downloading"
  $closed = Wait-Until 180 { $lu.HasExited }
  # the relaunched launcher must not offer the same test build again
  Write-Manifest $Version $tname $tsha $tsize $good ""
  Check $closed "update: verified download, setup started, the launcher closed itself"
  $back = Wait-Until 300 { Get-Process Fruitcraft -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $lu.Id -and $_.MainWindowHandle -ne 0 } }
  Start-Sleep 10   # the relaunched launcher plays its intro
  $nl = Get-Process Fruitcraft -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($nl) { Front $nl }
  Shot "update-4-relaunched"
  $slog = Get-Content "$env:TEMP\FruitcraftUpdate\setup.log" -ErrorAction SilentlyContinue
  $slog | ForEach-Object { Note "setup.log: $_" }
  (Launcher-Log | Select-String -SimpleMatch "update:" | Select-Object -Last 12) | ForEach-Object { Note "launcher: $_" }
  Check ((@($slog) -match "\] installed$").Count -gt 0) "update: the silent setup installed the new build (setup.log)"
  Check ($null -ne $back) "update: the setup reinstalled silently and started the launcher again"
  Check (Test-Path "$installDir\update-test-build.txt") "update: the newer test build is installed in the same folder"
  Check ((Launcher-Log | Select-String -SimpleMatch "(mirror 2)") -ne $null) "update: the dead first mirror fell back to the second URL"
  Check ((Launcher-Log | Select-String -SimpleMatch "verified (sha256 $tsha") -ne $null) "update: SHA-256 verified before running the setup"
  $cfgAfter = Get-Content "$installDir\debug.config" -Raw -Encoding utf8
  Check ($cfgAfter -eq $cfgBefore) "update: debug.config kept (the player's own settings)"
  $profilesAfter = @(Get-ChildItem "$env:APPDATA\Fruitcraft\profiles" -Directory | Where-Object { Test-Path "$($_.FullName)\profile.txt" }).Count
  Check ($profilesAfter -eq $profilesBefore) "update: profiles kept ($profilesBefore -> $profilesAfter)"
  if ($folder1) { Check (Test-Path "$folder1\settings.txt") "update: profile 1's game save kept" }
  Check (Test-Path $key) "update: still registered in Installed apps"
  Get-Process Fruitcraft -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 2
  Copy-Item "$installDir\fruitcraft.log" (Join-Path $Out "fruitcraft-after-update.log") -ErrorAction SilentlyContinue
} else {
  Check $false "update: test build / installed launcher missing (-UpdateSetup '$UpdateSetup')"
}
if ($httpd -and -not $httpd.HasExited) { Stop-Process -Id $httpd.Id -Force -ErrorAction SilentlyContinue }

# ------------------------------------------------------------------ 6. uninstall
$entry = Get-ItemProperty $key -ErrorAction SilentlyContinue
if ($entry) {
  Note "uninstall: $($entry.QuietUninstallString)"
  $p = Start-Process -FilePath "cmd.exe" -ArgumentList "/c", $entry.QuietUninstallString -Wait -PassThru
  Check ($p.ExitCode -eq 0) "QuietUninstallString exit code 0"
  [void](Wait-Until 20 { -not (Test-Path $installDir) })
  Check (-not (Test-Path $installDir)) "uninstall removed $installDir"
  Check (-not (Test-Path $key)) "uninstall removed the uninstall entry"
  Check (-not (Test-Path "$desktop\Fruitcraft.lnk")) "uninstall removed the desktop shortcut"
  Check (Test-Path "$settingsDir\profiles") "uninstall kept the launcher profiles"
}
Note "done: $failed failure(s)"
Get-Content $results
exit $failed
