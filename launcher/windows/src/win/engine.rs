//! Starting the Solar2D runtime and watching it until it exits.
use super::sys;
use super::wide::wide;
use crate::logf;
use crate::paths::Install;
use crate::server::Server;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::System::Threading::WaitForSingleObject;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetWindow, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsHungAppWindow, IsWindow, IsWindowVisible, IsZoomed, PostMessageW,
    SendMessageTimeoutW, ShowWindowAsync, GW_OWNER, SMTO_ABORTIFHUNG, SW_MAXIMIZE, WM_CLOSE,
    WM_SETTEXT,
};

/// What the launcher tells the game.
pub struct LaunchSpec<'a> {
    pub install: &'a Install,
    pub profile: usize,
    pub server: Server,
    pub log_dir: &'a Path,
    /// Start the `engine-softgl` twin (Mesa llvmpipe) instead of `engine`.
    pub software_gl: bool,
}

/// Starts `engine\Corona.Shell.exe <data\main.lua>`. Arguments are quoted
/// and the environment is passed as Unicode by `std::process::Command`.
pub fn spawn(spec: &LaunchSpec) -> io::Result<Child> {
    let exe = spec.install.engine_for(spec.software_gl);
    let dir = exe.parent().unwrap_or(Path::new("."));
    let mut cmd = Command::new(exe);
    if spec.software_gl {
        // Mesa: the CPU rasteriser, never the D3D12 path
        cmd.env("GALLIUM_DRIVER", "llvmpipe");
    }
    cmd.arg(spec.install.main_lua())
        .current_dir(dir)
        .env("FRUITCRAFT_SERVER", spec.server.env_value())
        .env("FRUITCRAFT_LOGDIR", spec.log_dir)
        .env("FRUITCRAFT_PROFILE", spec.profile.to_string())
        // all profiles share one Solar2D sandbox on Windows: let the bootstrap
        // give profiles 2..4 their own save folder and device id
        .env("FRUITCRAFT_PROFILE_ISOLATION", "1")
        // valid NUL handles instead of the missing ones of a GUI process
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    logf!(
        "starting engine: {:?} {:?} (cwd {:?}, profile {}, server {}, software OpenGL {})",
        exe,
        spec.install.main_lua(),
        dir,
        spec.profile,
        spec.server.env_value(),
        spec.software_gl
    );
    let child = cmd.spawn()?;
    logf!("engine pid {}", child.id());
    Ok(child)
}

/// How a session ended.
pub struct Outcome {
    pub exit_code: Option<i64>,
    pub ran_for: Duration,
    pub window_seen: bool,
    /// The runtime reported that the OpenGL driver is too old (its
    /// "OpenGL 2.1 or higher is required" dialog); the dialog was closed.
    pub gl_error: bool,
}

/// Seconds a window may stay "not responding" before the player is told.
const HUNG_REPORT_AFTER: Duration = Duration::from_secs(30);

/// Watches the engine until it exits. `on_hung` runs once when its window
/// stops responding for `HUNG_REPORT_AFTER` (it may block, e.g. a message box).
pub fn supervise(mut child: Child, on_hung: impl Fn()) -> Outcome {
    let pid = child.id();
    let process = child.as_raw_handle();
    let started = Instant::now();
    let mut window: Option<HWND> = None;
    let mut window_seen = false;
    let mut seen_at: Option<Instant> = None;
    let mut placed = false;
    let mut hung_since: Option<Instant> = None;
    let mut hung_reported = false;
    let mut missing_logged = false;
    let mut gl_error_at: Option<Instant> = None;

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let ran_for = started.elapsed();
                logf!("engine exited: {status} after {} s", ran_for.as_secs());
                return Outcome {
                    exit_code: status.code().map(i64::from),
                    ran_for,
                    window_seen,
                    gl_error: gl_error_at.is_some(),
                };
            }
            Ok(None) => {}
            Err(e) => {
                logf!("cannot query the engine process: {e}");
                return Outcome {
                    exit_code: None,
                    ran_for: started.elapsed(),
                    window_seen,
                    gl_error: gl_error_at.is_some(),
                };
            }
        }
        // SAFETY: the process handle is owned by `child` and alive.
        unsafe { WaitForSingleObject(process as _, 1000) };

        match gl_error_at {
            None => {
                if let Some(dialog) = find_dialog(pid, "OpenGL") {
                    logf!("engine reports an unsupported OpenGL driver: closing its dialog");
                    gl_error_at = Some(Instant::now());
                    // SAFETY: asynchronous; the dialog may already be gone.
                    unsafe { PostMessageW(dialog, WM_CLOSE, 0, 0) };
                }
            }
            Some(t) if t.elapsed() > Duration::from_secs(5) => {
                logf!("engine still running after its OpenGL error: stopping it");
                let _ = child.kill();
            }
            Some(_) => {}
        }
        if gl_error_at.is_some() {
            continue;
        }

        // SAFETY: IsWindow accepts any value.
        if window.is_some_and(|w| unsafe { IsWindow(w) } == 0) {
            window = None;
        }
        if window.is_none() {
            window = find_main_window(pid);
            if let Some(w) = window {
                window_seen = true;
                seen_at = Some(Instant::now());
                logf!(
                    "engine window found: '{}' {}",
                    window_title(w),
                    rect_text(w)
                );
            }
        }
        let Some(w) = window else {
            if !missing_logged && !window_seen && started.elapsed() > Duration::from_secs(45) {
                missing_logged = true;
                logf!("no engine window after 45 s (engine still running)");
            }
            continue;
        };

        // let the runtime finish its own sizing first, then fix title and size once
        if !placed && seen_at.is_some_and(|t| t.elapsed() >= Duration::from_secs(2)) {
            placed = true;
            place_window(w);
        }

        // SAFETY: w is a window handle (possibly stale, which the API tolerates).
        if unsafe { IsHungAppWindow(w) } != 0 {
            let since = *hung_since.get_or_insert_with(Instant::now);
            if !hung_reported && since.elapsed() >= HUNG_REPORT_AFTER {
                hung_reported = true;
                logf!(
                    "engine window not responding for {} s",
                    since.elapsed().as_secs()
                );
                on_hung();
            }
        } else if hung_since.take().is_some() {
            logf!("engine window responding again");
        }
    }
}

struct Search {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the &mut Search passed to EnumWindows below.
    let search = unsafe { &mut *(lparam as *mut Search) };
    let mut pid = 0u32;
    // SAFETY: valid window handle from EnumWindows, valid out pointer.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    // SAFETY: as above.
    let top_level = unsafe { IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() };
    if pid == search.pid && top_level && class_name(hwnd) != "#32770" {
        search.found = hwnd;
        return 0; // stop
    }
    1
}

fn class_name(w: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: buf is writable for its length.
    let n = unsafe { GetClassNameW(w, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

struct DialogSearch {
    pid: u32,
    needle: &'static str,
    found: HWND,
}

unsafe extern "system" fn child_has_text(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the &mut DialogSearch of dialog_proc.
    let search = unsafe { &mut *(lparam as *mut DialogSearch) };
    if window_title(hwnd).contains(search.needle) {
        search.found = hwnd;
        return 0;
    }
    1
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the &mut DialogSearch passed to EnumWindows below.
    let search = unsafe { &mut *(lparam as *mut DialogSearch) };
    let mut pid = 0u32;
    // SAFETY: valid window handle from EnumWindows, valid out pointer.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid != search.pid || class_name(hwnd) != "#32770" {
        return 1;
    }
    // SAFETY: the callback only touches `search`, alive for the call.
    unsafe { EnumChildWindows(hwnd, Some(child_has_text), lparam) };
    if !search.found.is_null() {
        search.found = hwnd;
        return 0;
    }
    1
}

/// A message box of the engine whose text contains `needle`.
fn find_dialog(pid: u32, needle: &'static str) -> Option<HWND> {
    let mut search = DialogSearch {
        pid,
        needle,
        found: std::ptr::null_mut(),
    };
    // SAFETY: the callbacks only use `search`, which outlives the call.
    unsafe {
        EnumWindows(
            Some(dialog_proc),
            &mut search as *mut DialogSearch as LPARAM,
        )
    };
    (!search.found.is_null()).then_some(search.found)
}

/// The engine's visible, unowned top-level window (not one of its dialogs).
fn find_main_window(pid: u32) -> Option<HWND> {
    let mut search = Search {
        pid,
        found: std::ptr::null_mut(),
    };
    // SAFETY: the callback only uses `search`, which outlives the call.
    unsafe { EnumWindows(Some(enum_proc), &mut search as *mut Search as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}

fn window_title(w: HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: buf is writable for its length. GetWindowTextW does not send a
    // message to another process's window, so it cannot hang on it.
    let n = unsafe { GetWindowTextW(w, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn rect_text(w: HWND) -> String {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: valid out pointer.
    if unsafe { GetWindowRect(w, &mut r) } == 0 {
        return "(no rect)".into();
    }
    format!(
        "{}x{} at {},{}",
        r.right - r.left,
        r.bottom - r.top,
        r.left,
        r.top
    )
}

/// Title "Fruitcraft" and a maximised landscape window. Nothing here can block
/// on a hung engine: the title goes through SendMessageTimeout, the size
/// through ShowWindowAsync.
fn place_window(w: HWND) {
    if window_title(w) != "Fruitcraft" {
        let title = wide("Fruitcraft");
        let mut result = 0usize;
        // SAFETY: title outlives the (bounded) synchronous call.
        unsafe {
            SendMessageTimeoutW(
                w,
                WM_SETTEXT,
                0,
                title.as_ptr() as LPARAM,
                SMTO_ABORTIFHUNG,
                1000,
                &mut result,
            )
        };
    }
    // SAFETY: plain query.
    if unsafe { IsZoomed(w) } != 0 {
        logf!("engine window already maximised: {}", rect_text(w));
        return;
    }
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: valid out pointer.
    unsafe { GetWindowRect(w, &mut r) };
    let area = sys::work_area();
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    if ww < area.w * 9 / 10 || wh < area.h * 9 / 10 || wh > ww {
        logf!(
            "engine window {} is small or portrait: maximising",
            rect_text(w)
        );
        // SAFETY: asynchronous; never waits for the engine thread.
        unsafe { ShowWindowAsync(w, SW_MAXIMIZE) };
    }
}
