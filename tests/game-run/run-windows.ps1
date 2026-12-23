<#
  Runs the real game (engine + original bytecode) on a Windows CI runner and
  records what happens: a screenshot every few seconds, every window and
  dialog the engine opens (with its text), fruitcraft-engine.log and the
  engine's save folder.

    run-windows.ps1 -Engine <engine dir> -Data <data dir> -Out <folder>
                    [-Seconds 240] [-Actions actions.txt] [-SoftGL <dir with opengl32.dll>]

  actions.txt: one action per line, "<when> <verb> <args>"; <when> is seconds
  since the engine started, or "@<scene>+<seconds>" = seconds after the
  bootstrap's scene tracer first logged that scene/overlay name; a suffix
  "!<scene>" drops the action once that scene was seen:
    30 click 0.5 0.8        left click at 50 % / 80 % of the game's client area
    35 tap 256 160          left click at game content coordinates (letterboxed
                            -ContentW x -ContentH points, default 512 x 320)
    40 key {ESC}            WScript SendKeys syntax
    50 type hello           literal text
    60 shot name            extra screenshot
    70 dialogs ok           press the default button of every engine dialog
#>
param(
  [Parameter(Mandatory)] [string] $Engine,
  [Parameter(Mandatory)] [string] $Data,
  [Parameter(Mandatory)] [string] $Out,
  [int] $Seconds = 240,
  [int] $Every = 10,
  [string] $Actions = "",
  [string] $SoftGL = "",
  [double] $ContentW = 512,
  [double] $ContentH = 320,
  [switch] $ShotAfterAction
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
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr p, EnumProc f, IntPtr l);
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
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static string Text(IntPtr h) { var s = new StringBuilder(2048); GetWindowText(h, s, 2048); return s.ToString(); }
  public static string Cls(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  public static List<IntPtr> Top(uint pid) {
    var r = new List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) r.Add(h); return true; }, IntPtr.Zero);
    return r;
  }
  public static List<IntPtr> Children(IntPtr parent) {
    var r = new List<IntPtr>();
    EnumChildWindows(parent, (h, l) => { r.Add(h); return true; }, IntPtr.Zero);
    return r;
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
$events = Join-Path $Out "events.txt"
function Note($msg) {
  $line = "{0:000.0}s {1}" -f $script:clock.Elapsed.TotalSeconds, $msg
  Add-Content -Path $events -Value $line -Encoding utf8
  Write-Host $line
}
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $Out "$name.png"))
  $g.Dispose(); $bmp.Dispose()
}
function Describe-Windows($procId) {
  $lines = @()
  foreach ($h in [W]::Top([uint32]$procId)) {
    $r = New-Object W+RECT; [void][W]::GetWindowRect($h, [ref]$r)
    $c = New-Object W+RECT; [void][W]::GetClientRect($h, [ref]$c)
    $lines += "  window '{0}' class {1} rect {2},{3} {4}x{5} client {6}x{7}" -f ([W]::Text($h)), ([W]::Cls($h)), $r.L, $r.T, ($r.R - $r.L), ($r.B - $r.T), $c.R, $c.B
    foreach ($k in [W]::Children($h)) {
      $t = [W]::Text($k)
      if ($t) { $lines += "    child {0}: {1}" -f ([W]::Cls($k)), ($t -replace "`r?`n", " | ") }
    }
  }
  return $lines
}
function Main-Window($procId) {
  foreach ($h in [W]::Top([uint32]$procId)) {
    if ([W]::Cls($h) -ne "#32770") { return $h }
  }
  return [IntPtr]::Zero
}

# ------------------------------------------------------------------ run dir
$runEngine = Join-Path $Out "_engine"
Copy-Item -Recurse -Force $Engine $runEngine
if ($SoftGL) {
  Copy-Item (Join-Path $SoftGL "*.dll") $runEngine
  $env:GALLIUM_DRIVER = "llvmpipe"
}
Get-ChildItem $runEngine | ForEach-Object { "{0,10} {1}" -f $_.Length, $_.Name } | Set-Content (Join-Path $Out "engine-files.txt")
$dataDir = (Resolve-Path $Data).Path
$env:FRUITCRAFT_LOGDIR = $Out
$env:FRUITCRAFT_DEBUG = "1"
if (-not $env:FRUITCRAFT_SERVER) { $env:FRUITCRAFT_SERVER = "global" }
if (-not $env:FRUITCRAFT_PROFILE) { $env:FRUITCRAFT_PROFILE = "1" }

$plan = @()
if ($Actions -and (Test-Path $Actions)) {
  foreach ($l in Get-Content $Actions) {
    $l = $l.Trim()
    if (-not $l -or $l.StartsWith("#")) { continue }
    $parts = $l -split "\s+", 3
    $at = 0.0; $scene = ""; $unless = ""
    $when = $parts[0]
    if ($when.Contains("!")) { $unless = $when.Split("!")[1]; $when = $when.Split("!")[0] }
    if ($when.StartsWith("@")) {
      $m = [regex]::Match($when, '^@([^+]+)\+?([0-9.]*)$')
      $scene = $m.Groups[1].Value
      $at = $(if ($m.Groups[2].Value) { [double]$m.Groups[2].Value } else { 0.0 })
    } else { $at = [double]$when }
    $plan += [pscustomobject]@{ At = $at; Scene = $scene; Unless = $unless; Verb = $parts[1]; Arg = $(if ($parts.Count -gt 2) { $parts[2] } else { "" }); Done = $false }
  }
}

$script:clock = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath (Join-Path $runEngine "Corona.Shell.exe") -ArgumentList ('"' + (Join-Path $dataDir "main.lua") + '"') -WorkingDirectory $runEngine -PassThru
Note "engine pid $($p.Id) (server $env:FRUITCRAFT_SERVER, softgl '$SoftGL')"
$ws = New-Object -ComObject WScript.Shell
$lastDesc = ""
$nextShot = 2
$sceneSeen = @{}
$logPath = Join-Path $Out "fruitcraft-engine.log"
while ($script:clock.Elapsed.TotalSeconds -lt $Seconds) {
  Start-Sleep -Milliseconds 500
  $t = $script:clock.Elapsed.TotalSeconds
  if ($p.HasExited) { Note "engine exited with code $($p.ExitCode)"; Shot ("t{0:000}-exit" -f [int]$t); break }
  $desc = (Describe-Windows $p.Id) -join "`n"
  if ($desc -ne $lastDesc) { Note "windows:`n$desc"; $lastDesc = $desc }
  if (Test-Path $logPath) {
    foreach ($l in (Get-Content $logPath -Encoding utf8 | Select-String -SimpleMatch "[scene] ")) {
      foreach ($m in [regex]::Matches($l.Line, '(scene|overlay)=(\S+)')) {
        $n = $m.Groups[2].Value
        if (-not $sceneSeen.ContainsKey($n)) { $sceneSeen[$n] = $t; Note "scene seen: $n" }
      }
    }
  }
  foreach ($a in $plan) {
    if ($a.Done) { continue }
    if ($a.Unless -and $sceneSeen.ContainsKey($a.Unless)) { $a.Done = $true; continue }
    if ($a.Scene) {
      if (-not $sceneSeen.ContainsKey($a.Scene) -or $t -lt $sceneSeen[$a.Scene] + $a.At) { continue }
    } elseif ($t -lt $a.At) { continue }
    $a.Done = $true
    $h = Main-Window $p.Id
    switch ($a.Verb) {
      "click" {
        $xy = $a.Arg -split "\s+"
        $c = New-Object W+RECT; [void][W]::GetClientRect($h, [ref]$c)
        $pt = New-Object W+POINT; [void][W]::ClientToScreen($h, [ref]$pt)
        $x = [int]($pt.X + [double]$xy[0] * $c.R); $y = [int]($pt.Y + [double]$xy[1] * $c.B)
        [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 200
        [W]::Click($x, $y)
        Note "click $($a.Arg) -> screen $x,$y"
      }
      "tap" {
        $xy = $a.Arg -split "\s+"
        $c = New-Object W+RECT; [void][W]::GetClientRect($h, [ref]$c)
        $pt = New-Object W+POINT; [void][W]::ClientToScreen($h, [ref]$pt)
        $scale = [Math]::Min($c.R / $ContentW, $c.B / $ContentH)
        $ox = ($c.R - $ContentW * $scale) / 2; $oy = ($c.B - $ContentH * $scale) / 2
        $x = [int]($pt.X + $ox + [double]$xy[0] * $scale); $y = [int]($pt.Y + $oy + [double]$xy[1] * $scale)
        [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 200
        [W]::Click($x, $y)
        Note "tap $($a.Arg) -> screen $x,$y"
      }
      "key" { [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 200; $ws.SendKeys($a.Arg); Note "key $($a.Arg)" }
      "type" { [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 200; $ws.SendKeys($a.Arg); Note "type $($a.Arg)" }
      "shot" { Shot $a.Arg; Note "shot $($a.Arg)" }
      "dialogs" {
        foreach ($d in [W]::Top([uint32]$p.Id)) {
          if ([W]::Cls($d) -eq "#32770") {
            Note "closing dialog '$([W]::Text($d))'"
            [void][W]::SetForegroundWindow($d); Start-Sleep -Milliseconds 200; $ws.SendKeys("{ENTER}")
          }
        }
      }
    }
    if ($ShotAfterAction -and $a.Verb -ne "shot") {
      Start-Sleep -Milliseconds 1500
      Shot ("a{0:000}-{1}" -f [int]$t, $a.Verb)
    }
  }
  if ($t -ge $nextShot) { Shot ("t{0:000}" -f [int]$t); $nextShot += $Every }
}
Shot "final"
if (-not $p.HasExited) {
  Note "final windows:`n$((Describe-Windows $p.Id) -join "`n")"
  Stop-Process -Id $p.Id -Force
}
Start-Sleep 2
# the engine's sandbox (Documents/Caches) lives under %APPDATA%
Get-ChildItem -Recurse -Force $env:APPDATA -ErrorAction SilentlyContinue |
  Where-Object { $_.FullName -match "Fruitcraft|Corona|Solar|TOD" } |
  ForEach-Object { "{0,10} {1}" -f $_.Length, $_.FullName } | Set-Content (Join-Path $Out "appdata-files.txt")
Remove-Item -Recurse -Force $runEngine -ErrorAction SilentlyContinue
Note "done"
