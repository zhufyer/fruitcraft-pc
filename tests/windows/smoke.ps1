<#
  End-to-end test of the Windows release on a CI runner (no GPU: the launcher
  must pick the software OpenGL engine by itself):

    smoke.ps1 -Setup fruitcraft-vX-setup.exe -Out out [-Version X.Y.Z]

   1. silent install into a test folder, check files + uninstall entry,
      silent uninstall, check everything is gone
   2. setup window: welcome / options pages, install with Enter (default
      folder), installing + finish pages, shortcuts, "launch now"
   3. launcher: home / account / settings tabs
   4. Play: the game window must be borderless (no WS_CAPTION), carry an
      icon and reach Scenes.ChooseDeck (tutorial taps); F11 -> large window
   5. back in the launcher: account tab (recovery code read from the game's
      settings.txt), a second profile (Ctrl+N) plays as a separate account
      (own save folder + device id)
   6. uninstall through the registered QuietUninstallString
  Screenshots: <Out>/v<Version>-*.png; results: <Out>/results.txt (PASS/FAIL lines).
#>
param(
  [Parameter(Mandatory)] [string] $Setup,
  [Parameter(Mandatory)] [string] $Out,
  [string] $Version = "0.2.2"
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
  foreach ($h in [W]::Top([uint32]$procId)) { if ([W]::Cls($h) -ne "#32770") { return $h } }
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

# ------------------------------------------------------------------ 1. silent
$silentDir = "C:\fc-silent-test"
$p = Start-Process -FilePath $Setup -ArgumentList "--silent", "--dir", $silentDir, "--no-shortcuts" -Wait -PassThru
Check ($p.ExitCode -eq 0) "silent install exit code 0 (got $($p.ExitCode))"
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
$p = Start-Process -FilePath "$silentDir\uninstall.exe" -ArgumentList "--uninstall", "--silent" -Wait -PassThru
Check ($p.ExitCode -eq 0) "silent uninstall exit code 0 (got $($p.ExitCode))"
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
Start-Sleep 6
if ($launcher) {
  $lh = Main-Window $launcher.Id
  Note "launcher window '$([W]::Text($lh))' $(Rect-Text $lh) style 0x$('{0:X8}' -f [W]::GetWindowLong($lh, -16))"
  Check (([W]::GetWindowLong($lh, -16) -band 0x00C00000) -eq 0) "launcher window is borderless"
  Front $launcher
  Shot "launcher-1-home"
  Keys $launcher "^{TAB}"
  Shot "launcher-2-account"
  Keys $launcher "^{TAB}"
  Shot "launcher-3-settings"
  Keys $launcher "^{TAB}"
}

# ------------------------------------------------------------------ 4. game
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
  $deadline = $clock.Elapsed.TotalSeconds + 240
  $nextTap = $clock.Elapsed.TotalSeconds + 14
  while ($clock.Elapsed.TotalSeconds -lt $deadline) {
    Start-Sleep -Milliseconds 700
    if ($eng.HasExited) { Note "[$tag] engine exited"; break }
    $lines = $(if (Test-Path $log) { Get-Content $log -Encoding utf8 | Select-Object -Skip $before } else { @() })
    if ($lines | Select-String -SimpleMatch "scene=Scenes.ChooseDeck") { $seen = $true; break }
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
  Check $seen "[$tag] game reached Scenes.ChooseDeck"
  Start-Sleep 6
  Shot "$tag-2-choosedeck"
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
  Stop-Process -Id $eng.Id -Force
  Start-Sleep 6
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
if ($launcher -and -not $launcher.HasExited) {
  Front $launcher
  Keys $launcher "^{TAB}"
  Shot "launcher-4-account-after-game"
  Keys $launcher "^n"
  Shot "launcher-5-new-profile"
  Keys $launcher "{ENTER}"   # saves the name (focus is in the name box)
  Keys $launcher "^{TAB}"
  Keys $launcher "^{TAB}"
  $eng2 = Play-Until-ChooseDeck "game-profile2" 2
  if ($eng2 -and -not $eng2.HasExited) { Stop-Process -Id $eng2.Id -Force; Start-Sleep 6 }
  $info2 = Get-Content "$settingsDir\profiles\p2\game.txt" -ErrorAction SilentlyContinue
  Note "profile 2 game.txt: $($info2 -join ' | ')"
  $dev1 = ($info1 | Where-Object { $_ -like "device=*" })
  $dev2 = ($info2 | Where-Object { $_ -like "device=*" })
  Check ($info2 -match "fruitcraft-profile-2") "profile 2 has its own save folder"
  Check ($dev1 -and $dev2 -and ($dev1 -ne $dev2)) "profile 2 has its own device id ($dev1 / $dev2)"
  Front $launcher
  Shot "launcher-6-profile2"
  Stop-Process -Id $launcher.Id -Force -ErrorAction SilentlyContinue
}
Get-ChildItem $settingsDir -Recurse -ErrorAction SilentlyContinue | ForEach-Object { "{0,8} {1}" -f $_.Length, $_.FullName } |
  Set-Content (Join-Path $Out "launcher-settings-files.txt")
Copy-Item "$installDir\*.log" $Out -ErrorAction SilentlyContinue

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
