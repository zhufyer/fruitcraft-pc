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
    EnumWindows, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsHungAppWindow, IsWindow, IsWindowVisible, IsZoomed, SendMessageTimeoutW, ShowWindowAsync,
    GW_OWNER, SMTO_ABORTIFHUNG, SW_MAXIMIZE, WM_SETTEXT,
};

/// What the launcher tells the game.
pub struct LaunchSpec<'a> {
    pub install: &'a Install,
    pub profile: usize,
    pub server: Server,
    pub log_dir: &'a Path,
}

/// Starts `engine\Corona.Shell.exe <data\main.lua>`. Arguments are quoted
/// and the environment is passed as Unicode by `std::process::Command`.
pub fn spawn(spec: &LaunchSpec) -> io::Result<Child> {
    let mut cmd = Command::new(&spec.install.engine_exe);
    cmd.arg(spec.install.main_lua())
        .current_dir(spec.install.engine_dir())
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
        "starting engine: {:?} {:?} (cwd {:?}, profile {}, server {})",
        spec.install.engine_exe,
        spec.install.main_lua(),
        spec.install.engine_dir(),
        spec.profile,
        spec.server.env_value()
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

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let ran_for = started.elapsed();
                logf!("engine exited: {status} after {} s", ran_for.as_secs());
                return Outcome {
                    exit_code: status.code().map(i64::from),
                    ran_for,
                    window_seen,
                };
            }
            Ok(None) => {}
            Err(e) => {
                logf!("cannot query the engine process: {e}");
                return Outcome {
                    exit_code: None,
                    ran_for: started.elapsed(),
                    window_seen,
                };
            }
        }
        // SAFETY: the process handle is owned by `child` and alive.
        unsafe { WaitForSingleObject(process as _, 1000) };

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
            if !missing_logged && started.elapsed() > Duration::from_secs(45) {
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
    if pid == search.pid && top_level {
        search.found = hwnd;
        return 0; // stop
    }
    1
}

/// The engine's visible, unowned top-level window.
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
