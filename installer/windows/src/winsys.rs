//! Windows parts of installing: the per-user uninstall entry, shortcuts,
//! starting the launcher and removing the uninstaller after itself.
use crate::install::{LAUNCHER, SHORTCUT_NAME, UNINSTALLER, UNINSTALL_KEY};
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn w(s: &str) -> Vec<u16> {
    wide(OsStr::new(s))
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: a key we opened.
        unsafe { RegCloseKey(self.0) };
    }
}

fn set_sz(key: &Key, name: &str, value: &OsStr) -> io::Result<()> {
    let n = w(name);
    let v = wide(value);
    // SAFETY: NUL-terminated name and value; size in bytes incl. the NUL.
    let r = unsafe {
        RegSetValueExW(
            key.0,
            n.as_ptr(),
            0,
            REG_SZ,
            v.as_ptr() as *const u8,
            (v.len() * 2) as u32,
        )
    };
    if r != 0 {
        return Err(io::Error::from_raw_os_error(r as i32));
    }
    Ok(())
}

fn set_dword(key: &Key, name: &str, value: u32) -> io::Result<()> {
    let n = w(name);
    let bytes = value.to_le_bytes();
    // SAFETY: 4-byte value.
    let r = unsafe { RegSetValueExW(key.0, n.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4) };
    if r != 0 {
        return Err(io::Error::from_raw_os_error(r as i32));
    }
    Ok(())
}

/// Writes the "Installed apps" entry (HKCU: no admin rights needed).
pub fn register_uninstall(dir: &Path, size_kb: u32) -> io::Result<()> {
    let sub = w(UNINSTALL_KEY);
    let mut hkey: HKEY = std::ptr::null_mut();
    // SAFETY: valid out pointer; NUL-terminated sub key.
    let r = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if r != 0 {
        return Err(io::Error::from_raw_os_error(r as i32));
    }
    let key = Key(hkey);
    let uninstaller = dir.join(UNINSTALLER);
    let quoted = format!("\"{}\"", uninstaller.display());
    set_sz(&key, "DisplayName", OsStr::new("Fruitcraft PC (فروت‌کرفت)"))?;
    set_sz(
        &key,
        "DisplayVersion",
        OsStr::new(env!("CARGO_PKG_VERSION")),
    )?;
    set_sz(
        &key,
        "Publisher",
        OsStr::new("fruitcraft-pc (unofficial port)"),
    )?;
    set_sz(&key, "DisplayIcon", dir.join(LAUNCHER).as_os_str())?;
    set_sz(&key, "InstallLocation", dir.as_os_str())?;
    set_sz(
        &key,
        "UninstallString",
        OsStr::new(&format!("{quoted} --uninstall")),
    )?;
    set_sz(
        &key,
        "QuietUninstallString",
        OsStr::new(&format!("{quoted} --uninstall --silent")),
    )?;
    set_sz(
        &key,
        "URLInfoAbout",
        OsStr::new("https://github.com/zhufyer/fruitcraft-pc"),
    )?;
    set_dword(&key, "EstimatedSize", size_kb)?;
    set_dword(&key, "NoModify", 1)?;
    set_dword(&key, "NoRepair", 1)?;
    Ok(())
}

pub fn unregister_uninstall() {
    let sub = w(UNINSTALL_KEY);
    // SAFETY: NUL-terminated sub key of HKCU.
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, sub.as_ptr()) };
}

/// Install folder recorded by an earlier install.
pub fn installed_dir() -> Option<PathBuf> {
    let sub = w(UNINSTALL_KEY);
    let name = w("InstallLocation");
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: buffer and size describe each other.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    if r != 0 {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    let p = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    p.is_absolute().then_some(p)
}

/// Runs a PowerShell script (passed encoded, with values in the environment).
fn powershell(script: &str, env: &[(&str, &OsStr)]) -> io::Result<()> {
    let utf16: Vec<u8> = script
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let encoded = base64(&utf16);
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-EncodedCommand",
        &encoded,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .creation_flags(CREATE_NO_WINDOW);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let status = cmd.status()?;
    if !status.success() {
        return Err(io::Error::other(format!("powershell exited with {status}")));
    }
    Ok(())
}

const SHORTCUT_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ws = New-Object -ComObject WScript.Shell
function Make($folder) {
  if (-not (Test-Path -LiteralPath $folder)) { New-Item -ItemType Directory -Force -Path $folder | Out-Null }
  $l = $ws.CreateShortcut((Join-Path $folder ($env:FC_NAME + '.lnk')))
  $l.TargetPath = $env:FC_TARGET
  $l.WorkingDirectory = $env:FC_WORKDIR
  $l.IconLocation = $env:FC_TARGET + ',0'
  $l.Description = 'Fruitcraft PC'
  $l.Save()
}
if ($env:FC_DESKTOP -eq '1') { Make ([Environment]::GetFolderPath('Desktop')) }
if ($env:FC_STARTMENU -eq '1') { Make ([Environment]::GetFolderPath('Programs')) }
"#;

const REMOVE_SCRIPT: &str = r#"
foreach ($f in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {
  $p = Join-Path $f ($env:FC_NAME + '.lnk')
  if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force }
}
"#;

pub fn shortcuts(dir: &Path, desktop: bool, start_menu: bool) -> io::Result<()> {
    if !desktop && !start_menu {
        return Ok(());
    }
    let target = dir.join(LAUNCHER);
    powershell(
        SHORTCUT_SCRIPT,
        &[
            ("FC_NAME", OsStr::new(SHORTCUT_NAME)),
            ("FC_TARGET", target.as_os_str()),
            ("FC_WORKDIR", dir.as_os_str()),
            ("FC_DESKTOP", OsStr::new(if desktop { "1" } else { "0" })),
            (
                "FC_STARTMENU",
                OsStr::new(if start_menu { "1" } else { "0" }),
            ),
        ],
    )
}

pub fn remove_shortcuts() {
    let _ = powershell(REMOVE_SCRIPT, &[("FC_NAME", OsStr::new(SHORTCUT_NAME))]);
}

/// Waits up to `ms` for a process to exit (true: gone or never there).
pub fn wait_process(pid: u32, ms: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };
    // SAFETY: plain process handle, closed below.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return true;
        }
        let r = WaitForSingleObject(h, ms);
        CloseHandle(h);
        r == 0
    }
}

/// Starts the installed launcher.
pub fn launch(dir: &Path) -> io::Result<()> {
    Command::new(dir.join(LAUNCHER))
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

/// Removes `uninstall.exe` and the (now empty) folder. A running program
/// cannot delete itself, so a hidden `cmd` does it a moment after we exit.
pub fn finish_uninstall(dir: &Path) {
    let me = std::env::current_exe().ok();
    let uninstaller = dir.join(UNINSTALLER);
    let running_inside = me
        .as_ref()
        .is_some_and(|m| m.parent().is_some_and(|p| same(p, dir)));
    if !running_inside {
        let _ = std::fs::remove_file(&uninstaller);
        let _ = std::fs::remove_dir(dir);
        return;
    }
    let line = format!(
        "ping -n 3 127.0.0.1 >nul & del /f /q \"{}\" & rmdir \"{}\"",
        uninstaller.display(),
        dir.display()
    );
    let _ = Command::new("cmd.exe")
        .raw_arg(format!("/d /c \"{line}\""))
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn();
}

fn same(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
    };
    norm(a) == norm(b)
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
