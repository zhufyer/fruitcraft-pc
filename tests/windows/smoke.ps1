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
      debug workbench opens with the game (Lua console | game embedded in the
      center column | inspector): requests, eval off by default then on,
      read-only guard, completion, history, tables with pictures, tools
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
  [string] $Version = "0.2.5",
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
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool SetWindowText(IntPtr h, string s);
  // SetWindowText cannot change a control of another process: WM_SETTEXT can (the system copies the string)
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] public static extern IntPtr SendMessageS(IntPtr h, uint m, IntPtr w, string l);
  public static void SetText(IntPtr h, string s) { SendMessageS(h, 0x000C, IntPtr.Zero, s); }
  // GetWindowText cannot read a control of another process either: WM_GETTEXT can
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] public static extern IntPtr SendMessageSB(IntPtr h, uint m, IntPtr w, StringBuilder l);
  public static string CtlText(IntPtr h) { var s = new StringBuilder(4096); SendMessageSB(h, 0x000D, (IntPtr)4096, s); return s.ToString(); }
  // the whole text of a big edit control (request detail, console output)
  public static string CtlTextAll(IntPtr h) { int n = (int)SendMessage(h, 0x000E, IntPtr.Zero, IntPtr.Zero); var s = new StringBuilder(n + 2); SendMessageSB(h, 0x000D, (IntPtr)(n + 1), s); return s.ToString(); }
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
  public static IntPtr ChildOfProcess(IntPtr parent, uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumChildWindows(parent, (h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && found == IntPtr.Zero) { found = h; } return true; }, IntPtr.Zero);
    return found;
  }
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
  public static void RClick(int x, int y) {
    SetCursorPos(x, y);
    System.Threading.Thread.Sleep(80);
    mouse_event(0x0008, 0, 0, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(120);
    mouse_event(0x0010, 0, 0, 0, UIntPtr.Zero);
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
  foreach ($h in $all) { if ([W]::Cls($h) -ne "#32770" -and [W]::Cls($h) -ne "FruitcraftDebugConsole" -and [W]::Cls($h) -ne "FruitcraftDebugWorkbench") { return $h } }
  return [IntPtr]::Zero
}
function Workbench-Window($procId) {
  foreach ($h in [W]::Top([uint32]$procId)) { if ([W]::Cls($h) -eq "FruitcraftDebugWorkbench") { return $h } }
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
function Client-Text($h) {
  $c = New-Object W+RECT; [void][W]::GetClientRect($h, [ref]$c)
  return "{0}x{1}" -f ($c.R - $c.L), ($c.B - $c.T)
}
# a click / right click at logical launcher coordinates (layout.rs, 1000 x 640)
function Launcher-Point($p, $x, $y) {
  $h = Main-Window $p.Id
  $r = New-Object W+RECT; [void][W]::GetWindowRect($h, [ref]$r)
  $s = ($r.R - $r.L) / 1000.0
  return @([int]($r.L + $x * $s), [int]($r.T + $y * $s))
}
function LClick($p, $x, $y, $what) {
  Front $p; $pt = Launcher-Point $p $x $y; [W]::Click($pt[0], $pt[1]); Note "click $what ($x,$y)"; Start-Sleep -Milliseconds 700
}
function RClick($p, $x, $y, $what) {
  Front $p; $pt = Launcher-Point $p $x $y; [W]::RClick($pt[0], $pt[1]); Note "right click $what ($x,$y)"; Start-Sleep -Milliseconds 700
}
function Window-Txt() { return (Get-Content (Join-Path $env:APPDATA "Fruitcraft\window.txt") -Raw -ErrorAction SilentlyContinue) }
function Log-Has($text) {
  return ($null -ne (Get-Content "$installDir\fruitcraft.log" -Encoding utf8 -ErrorAction SilentlyContinue | Select-String -SimpleMatch $text | Select-Object -Last 1))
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
  Shot "launcher-4-display-settings"
  Keys $launcher "3"
  Shot "launcher-4b-debug-settings"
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
function Play-Until-ChooseDeck($tag, $profileId, $mode) {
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
  $client = Client-Text $gh
  Note "[$tag] client area $client (mode $mode)"
  if ($mode -eq "windowed") {
    Check (($style -band 0x00C00000) -eq 0x00C00000) "[$tag] windowed: the game window has a title bar (WS_CAPTION)"
    Check (($style -band 0x00040000) -ne 0) "[$tag] windowed: the game window has a sizing frame"
    Check ($client -eq "1280x720") "[$tag] windowed: client area exactly 1280x720 (got $client)"
  } elseif ($mode -eq "borderless") {
    Check (($style -band 0x00C00000) -eq 0) "[$tag] borderless: no title bar (WS_CAPTION off)"
    Check (($style -band 0x00040000) -eq 0) "[$tag] borderless: no sizing frame"
    Check ($client -eq "1280x720") "[$tag] borderless: client area exactly 1280x720 (got $client)"
  } else {
    Check (($style -band 0x00C00000) -eq 0) "[$tag] full screen: no title bar (WS_CAPTION off)"
    Check ((Rect-Text $gh) -eq ("0,0 {0}x{1}" -f $screen.Width, $screen.Height)) "[$tag] full screen: covers the screen ($(Rect-Text $gh))"
  }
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


# ------------------------------------------------------------------ debug workbench (5b)
# Debug mode on: Play opens the workbench (console | game | inspector); the
# game window lives in its center column. Driven through its control ids
# (launcher/windows/src/win/workbench.rs) and checked in fruitcraft.log.
function WB-Click($wb, $id, $what) {
  $c = [W]::GetDlgItem($wb, $id)
  [void][W]::SendMessage($wb, 0x0111, [IntPtr]$id, $c)
  Note "workbench: $what"
  Start-Sleep -Milliseconds 900
}
function WB-Run($wb, $code) {
  $c = [W]::GetDlgItem($wb, 1002)
  [W]::SetText($c, $code)
  WB-Click $wb 1003 "run: $code"
  Start-Sleep 2
}
function Log-Lines($text) {
  return @(Get-Content "$installDir\fruitcraft.log" -Encoding utf8 -ErrorAction SilentlyContinue | Select-String -SimpleMatch $text)
}
function Play-Debug-Workbench {
  $tag = "game-debug"
  $log = Join-Path $installDir "fruitcraft-engine.log"
  $before = $(if (Test-Path $log) { (Get-Content $log -Encoding utf8).Count } else { 0 })
  Keys $launcher "{ENTER}"
  $ok = Wait-Until 90 { Get-Process Corona.Shell -ErrorAction SilentlyContinue }
  Check $ok "[$tag] engine started"
  $eng = Get-Process Corona.Shell -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $eng) { return $null }
  $wb = [IntPtr]::Zero
  [void](Wait-Until 30 { $script:wbh = Workbench-Window $launcher.Id; $script:wbh -ne [IntPtr]::Zero })
  $wb = $script:wbh
  Check ($wb -ne [IntPtr]::Zero) "debug mode on: the debug workbench opened with the game"
  Check ((Console-Window $launcher.Id) -eq [IntPtr]::Zero) "workbench replaces the separate console window"
  if ($wb -eq [IntPtr]::Zero) { return $eng }
  Note "workbench window $(Rect-Text $wb) client $(Client-Text $wb)"
  $host1 = [W]::GetDlgItem($wb, 1500)
  # the game window: a child of the center column (or docked over it)
  $gh = [IntPtr]::Zero
  [void](Wait-Until 60 { $script:g = [W]::ChildOfProcess($wb, [uint32]$eng.Id); $script:g -ne [IntPtr]::Zero -or (Log-Has "game window docked over the center column") })
  $gh = $script:g
  $embedded = ($gh -ne [IntPtr]::Zero -and [W]::GetParent($gh) -eq $host1)
  $docked = Log-Has "game window docked over the center column"
  if ($docked -and $gh -eq [IntPtr]::Zero) { $gh = Main-Window $eng.Id }
  Note "[$tag] game window $gh embedded=$embedded docked=$docked rect $(if ($gh -ne [IntPtr]::Zero) { Rect-Text $gh }) host $(Rect-Text $host1)"
  Check ($embedded -or $docked) "workbench: the game sits in the center column ($(if ($embedded) { 'embedded as a child window' } else { 'docked' }))"
  Check (Log-Has "workbench: game embedded as a child window") "workbench: true embedding of the game window worked"
  Start-Sleep 3
  if ($gh -ne [IntPtr]::Zero) {
    $c = New-Object W+RECT; [void][W]::GetClientRect($gh, [ref]$c)
    $hr = New-Object W+RECT; [void][W]::GetWindowRect($host1, [ref]$hr)
    $gr = New-Object W+RECT; [void][W]::GetWindowRect($gh, [ref]$gr)
    $ratio = $(if ($c.B -gt 0) { $c.R / [double]$c.B } else { 0 })
    Note "[$tag] game client $($c.R)x$($c.B) ratio $([Math]::Round($ratio, 4)); host $($hr.L),$($hr.T)-$($hr.R),$($hr.B); game $($gr.L),$($gr.T)-$($gr.R),$($gr.B)"
    Check ([Math]::Abs($ratio - 1280.0 / 720.0) -lt 0.01) "workbench: the game keeps its 16:9 aspect ($($c.R)x$($c.B))"
    Check ($gr.L -ge $hr.L - 1 -and $gr.T -ge $hr.T - 1 -and $gr.R -le $hr.R + 1 -and $gr.B -le $hr.B + 1) "workbench: the game is exactly inside the center column"
    $wr = New-Object W+RECT; [void][W]::GetClientRect($wb, [ref]$wr)
    $mid = ($hr.L + $hr.R) / 2.0; $pt = New-Object W+POINT; [void][W]::ClientToScreen($wb, [ref]$pt)
    $center = $pt.X + $wr.R / 2.0
    Check ([Math]::Abs($mid - $center) -lt 3) "workbench: the center column is centered (game mid $mid, window mid $center)"
  }
  Check (Wait-Until 60 { Log-Has "workbench: game connected" }) "bridge: the game connected over 127.0.0.1 with the session token"
  # play into the menu (tutorial taps in the middle of the embedded game)
  $seen = $false; $reached = "-"
  $deadline = $clock.Elapsed.TotalSeconds + 240
  $nextTap = $clock.Elapsed.TotalSeconds + 14
  while ($clock.Elapsed.TotalSeconds -lt $deadline) {
    Start-Sleep -Milliseconds 700
    if ($eng.HasExited) { Note "[$tag] engine exited"; break }
    $lines = $(if (Test-Path $log) { Get-Content $log -Encoding utf8 | Select-Object -Skip $before } else { @() })
    $hit = $lines | Select-String -Pattern "(?:scene=| scene )Scenes\.(ChooseDeck|Home)[ :]" | Select-Object -First 1
    if ($hit) { $seen = $true; $reached = $hit.Matches[0].Groups[1].Value; break }
    if ($clock.Elapsed.TotalSeconds -ge $nextTap -and $gh -ne [IntPtr]::Zero) {
      $c = New-Object W+RECT; [void][W]::GetClientRect($gh, [ref]$c)
      $pt = New-Object W+POINT; [void][W]::ClientToScreen($gh, [ref]$pt)
      $scale = [Math]::Min($c.R / 512.0, $c.B / 320.0)
      $x = [int]($pt.X + ($c.R - 512 * $scale) / 2 + 256 * $scale); $y = [int]($pt.Y + ($c.B - 320 * $scale) / 2 + 200 * $scale)
      [void][W]::SetForegroundWindow($wb); Start-Sleep -Milliseconds 150
      [W]::Click($x, $y)
      $nextTap = $clock.Elapsed.TotalSeconds + 5
    }
  }
  Check $seen "[$tag] game reached its menu inside the workbench (Scenes.$reached)"
  Start-Sleep 5
  # live requests
  $net = Log-Lines "workbench: NET "
  Note "[$tag] inspector requests: $($net.Count) ($((($net | Select-Object -First 4) | ForEach-Object { $_.Line -replace '^.*workbench: NET ', '' }) -join ' | '))"
  Check ($net.Count -gt 0) "inspector: live requests listed (time / type / method / endpoint / status / ms)"
  Check (@($net | Where-Object { $_.Line -match "NET READ POST player/load 200 \d+ms" }).Count -gt 0) "inspector: player/load shown as READ with status 200 and its duration"
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-1-requests"
  # readable traffic: the game encrypts its API calls (edata=..., XOR + base64);
  # the detail shows them decoded (default) and raw (wire). The workbench opens
  # the first player/load by itself.
  Check (Wait-Until 30 { (Log-Lines "workbench: DECODED #").Count -gt 0 }) "readable traffic: answers decoded after the game's own decryption"
  $decl = @(Log-Lines "workbench: DECODED #" | Where-Object { $_.Line -match " player/load: request via the game's xorEncrypt, answer \d+ chars via the game's (xorDecrypt|handler)" })
  Note "[$tag] $(($decl | Select-Object -First 1).Line -replace '^.*workbench: ', '')"
  Check ($decl.Count -gt 0) "readable traffic: player/load request captured before encryption and its answer after decryption"
  Check (@(Log-Lines "workbench: NET READ POST player/load 200" | Where-Object { $_.Line -match "\(request decoded\)" }).Count -gt 0) "readable traffic: player/load request decoded (edata)"
  $det = [W]::GetDlgItem($wb, 1203)
  [void](Wait-Until 15 { ([W]::CtlTextAll($det)) -match '"avatar_id":\s*\d' })
  $plain = [W]::CtlTextAll($det)
  Note "[$tag] decoded view: $($plain.Length) chars, first line: $(($plain -split "`r`n")[0])"
  Check ($plain -match "endpoint: player/load" -and $plain -match "view: متن ساده") "readable traffic: the detail opens in the decoded view (متن ساده)"
  Check ($plain -match '"avatar_id":\s*\d+' -and $plain -match "response \(decoded JSON, via the game's") "readable traffic: player/load answer is readable JSON (avatar_id)"
  Check ($plain -match "request \(decoded JSON, via the game's xorEncrypt\)" -and $plain -match "edata = ‹encrypted") "readable traffic: player/load request shown as JSON, edata marked as encrypted"
  Check ($plain -match "── request headers ──" -and $plain -match "Content-Type: ") "readable traffic: request headers listed"
  Check (-not ($plain -match '"restore_key":\s*"(?!\*\*\*")[^"]+')) "readable traffic: the restore key is masked in the decoded view"
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-1b-decoded"
  # the decoded answer: scroll the detail to its "response (decoded JSON" line
  $lines = $plain -split "`r`n"
  $ri = 0; for ($k = 0; $k -lt $lines.Count; $k++) { if ($lines[$k] -like "*response (decoded JSON*") { $ri = $k; break } }
  if ($ri -gt 2) { [void][W]::SendMessage($det, 0x00B6, [IntPtr]::Zero, [IntPtr]($ri - 2)) }   # EM_LINESCROLL
  Start-Sleep -Milliseconds 400
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-1d-decoded-answer"
  WB-Click $wb 1207 "view: raw"
  $raw = [W]::CtlTextAll($det)
  Check ($raw -match "view: خام" -and $raw -match "edata=" -and -not ($raw -match "avatar_id")) "readable traffic: the raw view shows the wire (edata=..., encrypted answer)"
  Check ($raw -ne $plain) "readable traffic: raw and decoded views differ"
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-1c-raw"
  WB-Click $wb 1206 "view: decoded"
  Check ((([W]::CtlTextAll($det)) -match '"avatar_id":\s*\d')) "readable traffic: back to the decoded view"
  # show secrets: local only; checked without writing anything out
  WB-Click $wb 1208 "show secrets"
  Check (Wait-Until 10 { Log-Has "workbench: secrets shown locally for request #" }) "readable traffic: show secrets asks the game for the unmasked copy"
  $shown = [W]::CtlTextAll($det)
  Check ($shown -match "secrets: SHOWN" -and -not ($shown -match '"restore_key":\s*"\*\*\*"')) "readable traffic: show secrets reveals the restore key locally"
  WB-Click $wb 1208 "hide secrets"
  $hidden = [W]::CtlTextAll($det)
  Check (-not ($hidden -match "secrets: SHOWN") -and -not ($hidden -match '"restore_key":\s*"(?!\*\*\*")[^"]+')) "readable traffic: hide secrets masks them again"
  $shown = $null
  # console words: req / req <n> / last print the decoded request + answer
  # (not $out: PowerShell names are case-insensitive and $Out is the output folder)
  $conOut = [W]::GetDlgItem($wb, 1001)
  WB-Run $wb "req"
  Check (Log-Has "workbench: console printed requests (List") "console: req lists the requests"
  $id = $(if ($plain -match "^#(\d+) ") { $Matches[1] } else { "1" })
  WB-Run $wb "req $id"
  $ct = [W]::CtlTextAll($conOut)
  Check ((Log-Has "workbench: console printed requests (One($id)") -and $ct -match '"avatar_id":\s*\d') "console: req $id prints player/load decoded (avatar_id)"
  WB-Run $wb "last"
  Check (Log-Has "workbench: console printed requests (Last") "console: last prints the newest answered request"
  WB-Click $wb 1005 "clear console"
  # Lua console: eval is off by default, the button turns it on
  WB-Run $wb "return 6*7"
  Check (Log-Has "workbench: eval refused (lua_console = 0)") "console: Lua eval is off by default (lua_console = 0)"
  WB-Click $wb 1006 "turn Lua eval on"
  $cfgNow = Get-Content "$installDir\debug.config" -Raw -Encoding utf8
  Check ($cfgNow -match "(?m)^lua_console = 1") "console: the button writes lua_console = 1 to debug.config"
  Check (Wait-Until 10 { Log-Has "workbench: the game confirmed Lua eval on" }) "console: the game confirmed Lua eval on"
  WB-Click $wb 1004 "help"
  Check (Log-Has "workbench: help shown") "console: built-in guide"
  WB-Run $wb "return 6*7"
  Check (Wait-Until 10 { (Log-Lines "ok: 42").Count -gt 0 }) "console: eval returns 42"
  WB-Run $wb "fcSmokeValue = 21"
  WB-Run $wb "return fcSmokeValue * 2, mainPlayer and mainPlayer.level"
  Check ((Log-Lines "ok: 42,").Count -gt 0) "console: a global set from the console is read back (local modify)"
  WB-Run $wb "return Data.BaseCards and #Data.BaseCards or 'not loaded'"
  Check (Wait-Until 10 { Log-Has "workbench: the game locked the server side read-only for this session" }) "read-only guard: eval on locks the whole game session read-only"
  # a made-up write endpoint: even a guard failure could change nothing on the server
  WB-Run $wb "network.request('https://' .. (_serverType == 'global' and 'global.fruitcraft.co' or 'iran.fruitcraft.ir') .. '/player/fcsmokewrite', 'POST', function() end)"
  Check (Wait-Until 10 { (Log-Lines "NET BLOCKED POST player/fcsmokewrite").Count -gt 0 }) "read-only guard: a non-read request from the console is BLOCKED"
  # a function that is not console code (own chunk name), scheduled from the console
  WB-Run $wb "timer.performWithDelay(200, loadstring([[network.request('https://' .. (_serverType == 'global' and 'global.fruitcraft.co' or 'iran.fruitcraft.ir') .. '/player/fcsmokescheduled', 'POST', function() end)]], '=game'))"
  Check (Wait-Until 10 { (Log-Lines "NET BLOCKED POST player/fcsmokescheduled").Count -gt 0 }) "read-only guard: a scheduled non-console function's write is BLOCKED (network layer, whole session)"
  $c = [W]::GetDlgItem($wb, 1002)
  [W]::SetText($c, "mainPla")
  [void][W]::PostMessage($c, 0x0100, [IntPtr]0x09, [IntPtr]0)
  Check (Wait-Until 10 { (Log-Has "workbench: complete 'mainPla' ->") -and ([W]::CtlText($c) -like "mainPlayer*") }) "console: Tab completes mainPla -> mainPlayer ($([W]::CtlText($c)))"
  [W]::SetText($c, "mainPlayer.go")
  [void][W]::PostMessage($c, 0x0100, [IntPtr]0x09, [IntPtr]0)
  Start-Sleep 2
  [W]::SetText($c, "")
  [void][W]::PostMessage($c, 0x0100, [IntPtr]0x26, [IntPtr]0)   # Up: history
  Start-Sleep 1
  $hist = Join-Path $installDir "fruitcraft-console-history.txt"
  Check ((Test-Path $hist) -and ((Get-Content $hist -Raw) -match "fcSmokeValue")) "console: history kept in fruitcraft-console-history.txt"
  WB-Run $wb "return dump(mainPlayer and mainPlayer.goldBuilding or scene(), 1)"
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-2-console"
  # the built-in guide wraps to the console column (no sideways scrolling)
  WB-Click $wb 1004 "help again (wrapped)"
  $hl = (Log-Lines "workbench: help shown (wrapped to " | Select-Object -Last 1).Line
  Check ($hl -match "wrapped to (\d+) columns" -and [int]$Matches[1] -ge 20) "console: help wraps to the column width ($hl)"
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-2b-help"
  # inspector: table of the game's own catalog with its pictures
  WB-Click $wb 1102 "tab: Table"
  Check (Wait-Until 20 { (Log-Lines "workbench: table Data.BaseCards:").Count -gt 0 -or (Log-Lines "workbench: table snapshot.cards:").Count -gt 0 }) "table: a catalog loaded on the Table tab"
  $tl = (Log-Lines "workbench: table " | Where-Object { $_.Line -match "rows" } | Select-Object -Last 1).Line
  Note "[$tag] $tl"
  Check ($tl -match ": (\d+) rows" -and [int]$Matches[1] -gt 0) "table: rows from the game ($tl)"
  Check ($tl -match "\((\d+) files found\)" -and [int]$Matches[1] -gt 0) "table: rows carry the game's own pictures"
  $lv = [W]::GetDlgItem($wb, 1303)
  $lr = New-Object W+RECT; [void][W]::GetWindowRect($lv, [ref]$lr)
  [void][W]::SetForegroundWindow($wb); Start-Sleep -Milliseconds 300
  [W]::Click($lr.L + 200, $lr.T + 10)
  Start-Sleep 1
  Check (Log-Has "workbench: table sorted by") "table: sortable by a column header click"
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-3-table"
  # tools
  WB-Click $wb 1103 "tab: Tools"
  Check (Wait-Until 10 { Log-Has "workbench: scenes: current Scenes." }) "tools: scene list with the current scene"
  WB-Click $wb 1401 "re-sync"
  Check (Wait-Until 10 { Log-Has "workbench: tool resync ok=true" }) "tools: re-sync rewrote the profile snapshot"
  WB-Click $wb 1402 "fetch fresh data"
  Check (Wait-Until 20 { (Log-Lines "NET REPLAY POST player/load 200").Count -gt 0 }) "tools: fetch fresh repeats the game's own player/load (read only) -> 200"
  WB-Click $wb 1403 "export JSON"
  WB-Click $wb 1404 "export CSV"
  $ex = @(Get-ChildItem (Join-Path $installDir "exports") -ErrorAction SilentlyContinue)
  Note "[$tag] exports: $(($ex | ForEach-Object Name) -join ', ')"
  Check (@($ex | Where-Object Name -like "fruitcraft-requests-*.json").Count -gt 0 -and @($ex | Where-Object Name -like "fruitcraft-requests-*.csv").Count -gt 0) "tools: requests exported as JSON and CSV"
  Check (@($ex | Where-Object Name -like "fruitcraft-table-*.csv").Count -gt 0) "tools: table exported as CSV"
  $j = $ex | Where-Object Name -like "fruitcraft-requests-*.json" | Select-Object -First 1
  if ($j) { Copy-Item $j.FullName (Join-Path $Out "workbench-requests.json") }
  if ($j) {
    $jl = @(Get-Content $j.FullName -Encoding utf8 | Where-Object { $_ -match '"endpoint":"player/load"' -and $_ -match '"response_decoded":"' })
    $okx = $false
    foreach ($l in $jl) {
      $rawResp = $(if ($l -match '"response":"([^"]*)"') { $Matches[1] } else { "" })
      if ($l -match '"response_decoded":"[^\n]*avatar_id' -and $rawResp -ne "" -and -not ($rawResp -match "avatar_id")) { $okx = $true }
    }
    Check $okx "tools: exported requests carry the decoded answer (avatar_id) beside the raw one"
  }
  WB-Click $wb 1405 "clear cache"
  Check (Wait-Until 10 { Log-Has "workbench: tool clearcache ok=true" }) "tools: clear cache"
  WB-Click $wb 1407 "scenes"
  [void][W]::SetForegroundWindow($wb); Start-Sleep 1
  Shot "workbench-4-tools"
  $all = Get-Content "$installDir\fruitcraft.log" -Encoding utf8 -ErrorAction SilentlyContinue
  Check (-not ($all | Select-String -Pattern "token=|FRUITCRAFT_DEVBRIDGE_TOKEN=")) "the bridge token never appears in the launcher log"
  $global:wbGame = $gh
  $global:wbWindow = $wb
  return $eng
}
function Close-Embedded-Game($eng, $tag) {
  if (-not $eng -or $eng.HasExited) { return }
  if ($global:wbGame -and [W]::IsWindow($global:wbGame)) { [void][W]::PostMessage($global:wbGame, 0x0010, [IntPtr]0, [IntPtr]0) }
  if (-not (Wait-Until 20 { $eng.HasExited })) {
    Note "[$tag] embedded game ignored WM_CLOSE: closing the workbench gives it back"
    if ($global:wbWindow) { [void][W]::PostMessage($global:wbWindow, 0x0010, [IntPtr]0, [IntPtr]0) }
    Start-Sleep 3
    $eng.Refresh(); [void]$eng.CloseMainWindow()
    if (-not (Wait-Until 15 { $eng.HasExited })) { Stop-Process -Id $eng.Id -Force }
  }
  Start-Sleep 4
  foreach ($h in [W]::Top([uint32]$launcher.Id)) {
    if ([W]::Cls($h) -eq "#32770") {
      Note "[$tag] launcher message box after the game: '$([W]::Text($h))'"
      Shot "$tag-msgbox"
      [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 300; $ws.SendKeys("{ENTER}"); Start-Sleep 1
    }
  }
  Note "[$tag] game closed (exit $($eng.ExitCode))"
  $wb = Workbench-Window $launcher.Id
  if ($wb -ne [IntPtr]::Zero) { [void][W]::PostMessage($wb, 0x0010, [IntPtr]0, [IntPtr]0); Start-Sleep 2 }
  Check ((Workbench-Window $launcher.Id) -eq [IntPtr]::Zero) "workbench closes cleanly after the session"
}

$eng = $null
if ($launcher) { $eng = Play-Until-ChooseDeck "game" 1 "windowed" }
if ($eng -and -not $eng.HasExited) {
  $gh = Main-Window $eng.Id
  $win = Rect-Text $gh
  [void][W]::SetForegroundWindow($gh); Start-Sleep -Milliseconds 300
  $ws.SendKeys("{F11}")
  Start-Sleep 4
  $full = Rect-Text $gh
  $fstyle = [W]::GetWindowLong($gh, -16)
  Note "F11: $win -> $full style 0x$('{0:X8}' -f $fstyle)"
  Check ($full -eq ("0,0 {0}x{1}" -f $screen.Width, $screen.Height) -and ($fstyle -band 0x00C00000) -eq 0) "F11: windowed -> full screen without title bar ($full)"
  Shot "game-3-fullscreen-f11"
  [void][W]::SetForegroundWindow($gh); Start-Sleep -Milliseconds 300
  $ws.SendKeys("{F11}")
  Start-Sleep 4
  $back = Rect-Text $gh
  $bclient = Client-Text $gh
  Note "F11 again: $full -> $back (client $bclient)"
  Check ($back -eq $win -and $bclient -eq "1280x720") "F11 again: back to the 1280x720 window at the same place ($back)"
  Shot "game-4-windowed-back"
  Close-Game $eng "game"
  $wt = Window-Txt
  Note "window.txt after the windowed session: $wt"
  Check ($wt -match "^windowed 1280x720 remember=1 rect=-?\d+,-?\d+,1280,720") "remember: the window's place and client size were saved (window.txt)"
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
  Shot "launcher-7b-account-buildings"
  Keys $launcher "4"
  Shot "launcher-7c-account-achievements"
  Keys $launcher "5"
  Shot "launcher-8-account-manage"
  if ($j) {
    $nb = @($j.buildings).Count; $na = @($j.achievement_list).Count
    $nu = @($j.achievement_list | Where-Object { $_.unlocked }).Count
    Note ("profile 1 snapshot: buildings={0} [{1}] achievement_list={2} (unlocked {3}) power={4} league_id={5} won={6} lost={7}" -f $nb, ((@($j.buildings) | ForEach-Object { "$($_.key)=$($_.level)" }) -join ","), $na, $nu, $j.player.power, $j.player.league_id, $j.player.won_battles, $j.player.lost_battles)
    Check ($nb -ge 2) "profile 1: buildings captured from the game (gold mine, bank, ...): $nb"
    Check ($na -ge 10) "profile 1: the game's full achievement list captured: $na"
    $imgOk = @($j.achievement_list | Where-Object { $_.image -and (Test-Path (Join-Path "$installDir\data" (("$($_.image)" -replace "/", "\")))) -or (Test-Path (Join-Path "$installDir\data" (("$($_.image)" -replace "/", "\") -replace "\.png$", "@2x.png"))) }).Count
    Check ($imgOk -ge [Math]::Min(10, $na)) "profile 1: achievement images are the game's own assets ($imgOk of $na found)"
    $gname = "$($j.player.name)"
    if ($gname -and $gname -ne "name not set") {
      Check (Log-Has "sidebar: profile 1 shown by in-game name") "sidebar shows profile 1 by its in-game name"
    } else {
      Note "profile 1 has no in-game name yet (sidebar keeps its default label)"
    }
  }
  Keys $launcher "1"
  Keys $launcher "^n"
  Shot "launcher-9-new-profile"
  Keys $launcher "{ENTER}"   # saves the name (focus is in the name box)
  # display settings: custom size, then the 1280x720 preset, borderless
  Keys $launcher "^{TAB}"    # account -> settings
  Keys $launcher "2"
  LClick $launcher 103 294 "size: custom"
  $ws.SendKeys("^a"); Start-Sleep -Milliseconds 200
  $ws.SendKeys("1440x810{ENTER}"); Start-Sleep 1
  $wt = Window-Txt
  Check ($wt -match "^windowed 1440x810 remember=1") "display: a custom size typed in the box is saved ($wt)"
  Shot "launcher-9b-display-custom"
  LClick $launcher 543 294 "size: 1280x720"
  LClick $launcher 376 190 "mode: borderless"
  $wt = Window-Txt
  Check ($wt -match "^borderless 1280x720 remember=1") "display: borderless + 1280x720 saved ($wt)"
  Shot "launcher-9c-display-borderless"
  Keys $launcher "1"
  Keys $launcher "^{TAB}"
  Keys $launcher "^{TAB}"
  $eng2 = Play-Until-ChooseDeck "game-profile2" 2 "borderless"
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
  Keys $launcher "3"
  Shot "launcher-12-debug-settings-on"
  Keys $launcher "2"
  LClick $launcher 155 190 "mode: full screen"
  $wt = Window-Txt
  Check ($wt -match "^fullscreen ") "display: full screen saved ($wt)"
  Keys $launcher "1"
  Keys $launcher "^{TAB}"
  Keys $launcher "^{TAB}"
  $eng3 = Play-Debug-Workbench
  $dl = $(if (Test-Path $debugLog) { Get-Content $debugLog -Encoding utf8 } else { @() })
  Note "debug stream: $($dl.Count) lines; NET> $(@($dl | Select-String -SimpleMatch '|NET>|').Count), NET< $(@($dl | Select-String -SimpleMatch '|NET<|').Count), SCENE $(@($dl | Select-String -SimpleMatch '|SCENE|').Count), VAL $(@($dl | Select-String -SimpleMatch '|VAL|').Count)"
  Check (@($dl | Select-String -SimpleMatch '|NET>|').Count -gt 0) "debug stream has the game's requests"
  Check (@($dl | Select-String -SimpleMatch '|NET<|').Count -gt 0) "debug stream has the server's responses"
  if (Test-Path $debugLog) { Copy-Item $debugLog $Out }
  Close-Embedded-Game $eng3 "game-debug"
  Front $launcher
  Keys $launcher "^{TAB}"
  Shot "launcher-13-account-after-debug-run"

  # ---------------------------------------------------------------- 5b'. deleting profiles
  $pdir = "$settingsDir\profiles"
  function Live-Profiles() { return @(Get-ChildItem $pdir -Directory | Where-Object { Test-Path "$($_.FullName)\profile.txt" }) }
  Keys $launcher "{DOWN}"    # wraps to profile 1: the list scrolls to the top
  # trash icon of row 3 (profile 3) -> dialog -> cancel
  LClick $launcher 785 244 "trash icon of profile 3"
  Check (Log-Has "delete dialog: profile 3") "trash icon opens the delete dialog"
  Shot "launcher-15-delete-dialog"
  LClick $launcher 175 450 "delete dialog: cancel"
  Check (Test-Path "$pdir\p3\profile.txt") "cancel keeps the profile"
  # right click -> context menu -> delete -> Enter
  RClick $launcher 880 244 "profile 3 row"
  Check (Log-Has "context menu: profile 3") "right click opens the profile's context menu"
  Shot "launcher-16-context-menu"
  LClick $launcher 647 326 "menu: delete"
  Shot "launcher-16b-delete-from-menu"
  Keys $launcher "{ENTER}"
  Check ((-not (Test-Path "$pdir\p3\profile.txt")) -and (Test-Path "$pdir\p3\profile.deleted.txt")) "context menu delete: profile 3 removed from the launcher"
  # Delete key on profile 2 with its save wiped
  Keys $launcher "{DOWN}"
  Keys $launcher "{DELETE}"
  Check (Log-Has "delete dialog: profile 2") "Delete key opens the dialog for the selected profile"
  LClick $launcher 376 323 "delete dialog: wipe save"
  Shot "launcher-17-delete-wipe"
  Keys $launcher "{ENTER}"
  $folder2 = ($info2 | Where-Object { $_ -like "folder=*" }) -replace "^folder=", ""
  Note "profile 2 save folder: $folder2 (exists: $(if ($folder2) { Test-Path $folder2 }))"
  Check ((-not (Test-Path "$pdir\p2\profile.txt")) -and $folder2 -and -not (Test-Path $folder2)) "delete with «حذف اطلاعات ذخیره‌شده»: profile 2 and only its own save folder removed"
  if ($folder1) { Check (Test-Path "$folder1\settings.txt") "profile 1's save untouched by the wipe of profile 2" }
  # delete every profile: the last one is replaced by a fresh «پروفایل ۱»
  for ($k = 0; $k -lt 12 -and (Live-Profiles).Count -gt 1; $k++) {
    Keys $launcher "{DELETE}"
    Keys $launcher "{ENTER}"
  }
  Keys $launcher "{DELETE}"
  Shot "launcher-18-delete-last"
  Keys $launcher "{ENTER}"
  $live = Live-Profiles
  $freshName = $(if ($live.Count -eq 1) { [IO.File]::ReadAllText("$($live[0].FullName)\profile.txt", [Text.Encoding]::UTF8).Trim() } else { "" })
  Note "after deleting every profile: $($live.Count) live ($(($live | ForEach-Object Name) -join ',')) name '$freshName'"
  Check ($live.Count -eq 1 -and $freshName -eq "پروفایل ۱" -and (Log-Has "fresh profile")) "deleting the last profile creates a fresh «پروفایل ۱»"
  if ($folder1) { Check (Test-Path "$folder1\settings.txt") "deleting profile 1 without the wipe keeps its game save" }
  Front $launcher
  Shot "launcher-19-fresh-profile"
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
