//! Starting the Solar2D runtime and watching it until it exits.
use super::sys;
use super::wide::wide;
use crate::geom::Rect;
use crate::logf;
use crate::paths::Install;
use crate::placement;
use crate::server::Server;
use crate::settings::WindowMode;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_F11,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindow,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow,
    IsIconic, IsWindow, IsWindowVisible, IsZoomed, LoadImageW, MsgWaitForMultipleObjects,
    PeekMessageW, PostMessageW, SendMessageTimeoutW, SetWindowLongPtrW, SetWindowPos,
    ShowWindowAsync, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON,
    MSG, PM_REMOVE, QS_ALLINPUT, SMTO_ABORTIFHUNG, SM_CXICON, SM_CXSMICON, SWP_ASYNCWINDOWPOS,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE, WM_CLOSE, WM_HOTKEY, WM_SETICON,
    WM_SETTEXT, WS_CAPTION, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE,
    WS_EX_WINDOWEDGE, WS_MAXIMIZE, WS_MAXIMIZEBOX, WS_POPUP, WS_THICKFRAME,
};

/// What the launcher tells the game.
pub struct LaunchSpec<'a> {
    pub install: &'a Install,
    /// Launcher profile id (= the game account).
    pub profile: usize,
    pub server: Server,
    pub log_dir: &'a Path,
    /// Start the `engine-softgl` twin (Mesa llvmpipe) instead of `engine`.
    pub software_gl: bool,
    pub window: WindowMode,
    /// File the bootstrap writes the profile's save folder and device id to.
    pub info_file: &'a Path,
    /// Restored backup files waiting for the game (when the folder exists).
    pub import_dir: &'a Path,
    /// `debug.config` the bootstrap reads, and the live debug stream it writes.
    pub debug_config: &'a Path,
    pub debug_log: &'a Path,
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
        // all profiles share one Solar2D sandbox on Windows: the bootstrap
        // gives every profile its own save folder and device id
        .env("FRUITCRAFT_PROFILE_ISOLATION", "1")
        .env("FRUITCRAFT_PROFILE_INFO", spec.info_file)
        .env("FRUITCRAFT_WINDOW", spec.window.as_str())
        .env("FRUITCRAFT_DEBUG_CONFIG", spec.debug_config)
        .env("FRUITCRAFT_DEBUG_LOG", spec.debug_log)
        .env_remove("FRUITCRAFT_PROFILE_IMPORT");
    if spec.import_dir.is_dir() {
        cmd.env("FRUITCRAFT_PROFILE_IMPORT", spec.import_dir);
    }
    cmd
        // valid NUL handles instead of the missing ones of a GUI process
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    logf!(
        "starting engine: {:?} {:?} (cwd {:?}, profile {}, server {}, software OpenGL {}, window {})",
        exe,
        spec.install.main_lua(),
        dir,
        spec.profile,
        spec.server.env_value(),
        spec.software_gl,
        spec.window.as_str()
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
    /// Window mode at the end (F11 switches it while the game runs).
    pub window: WindowMode,
}

/// Seconds a window may stay "not responding" before the player is told.
const HUNG_REPORT_AFTER: Duration = Duration::from_secs(30);

/// Watches the engine until it exits. `on_hung` runs once when its window
/// stops responding for `HUNG_REPORT_AFTER` (it may block, e.g. a message box).
pub fn supervise(
    mut child: Child,
    window_mode: WindowMode,
    scale: u32,
    on_hung: impl Fn(),
) -> Outcome {
    let pid = child.id();
    let process = child.as_raw_handle();
    let mut mode = window_mode;
    let icons = Icons::load();
    // F11: full screen <-> large window. A thread hotkey: only acted on while
    // the game window is in front.
    // SAFETY: plain registration for this thread; undone before returning.
    let hotkey =
        unsafe { RegisterHotKey(std::ptr::null_mut(), 1, MOD_NOREPEAT, VK_F11 as u32) } != 0;
    logf!(
        "F11 hotkey {}",
        if hotkey {
            "registered"
        } else {
            "not available"
        }
    );
    let outcome = supervise_loop(
        &mut child,
        pid,
        process as HANDLE,
        &mut mode,
        scale,
        &icons,
        on_hung,
    );
    if hotkey {
        // SAFETY: registered above on this thread.
        unsafe { UnregisterHotKey(std::ptr::null_mut(), 1) };
    }
    Outcome {
        window: mode,
        ..outcome
    }
}

#[allow(clippy::too_many_arguments)]
fn supervise_loop(
    child: &mut Child,
    pid: u32,
    process: HANDLE,
    mode: &mut WindowMode,
    scale: u32,
    icons: &Icons,
    on_hung: impl Fn(),
) -> Outcome {
    let started = Instant::now();
    let mut window: Option<HWND> = None;
    let mut window_seen = false;
    let mut seen_at: Option<Instant> = None;
    let mut placed = false;
    let mut toggle = false;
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
                    window: *mode,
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
                    window: *mode,
                };
            }
        }
        // wait for the process, a hotkey message or one second
        // SAFETY: the process handle is owned by `child` and alive.
        unsafe { MsgWaitForMultipleObjects(1, &process, 0, 1000, QS_ALLINPUT) };
        // SAFETY: zeroed MSG filled by PeekMessageW for this thread.
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if msg.message == WM_HOTKEY {
                toggle = true;
            }
        }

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

        if toggle {
            toggle = false;
            // SAFETY: plain query.
            let front = unsafe { GetForegroundWindow() };
            if placed && front == w {
                *mode = match *mode {
                    WindowMode::Fullscreen => WindowMode::Windowed,
                    WindowMode::Windowed => WindowMode::Fullscreen,
                };
                logf!("F11: window mode {}", mode.as_str());
                place_window(w, *mode, scale);
            }
        }
        // let the runtime finish its own sizing first, then title, icon and
        // the borderless placement; put it back whenever the runtime brings
        // its frame back (it does after some size changes)
        if !placed && seen_at.is_some_and(|t| t.elapsed() >= Duration::from_millis(1500)) {
            placed = true;
            set_title_and_icon(w, icons);
            place_window(w, *mode, scale);
        } else if placed && has_frame(w) {
            logf!("engine window got its frame back: {}", rect_text(w));
            place_window(w, *mode, scale);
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

/// The launcher's own icon (Fruitcraft's), for the game window and its task bar button.
struct Icons {
    big: HICON,
    small: HICON,
}

impl Icons {
    fn load() -> Icons {
        // SAFETY: resource id 1 of our own module (res/app.rc); shared
        // USER handles stay valid while the launcher runs.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let load =
                |size: i32| LoadImageW(module, 1 as *const u16, IMAGE_ICON, size, size, 0) as HICON;
            let big = load(GetSystemMetrics(SM_CXICON).max(32) * 2);
            let small = load(GetSystemMetrics(SM_CXSMICON).max(16));
            Icons { big, small }
        }
    }
}

fn send_bounded(w: HWND, msg: u32, wparam: usize, lparam: LPARAM) {
    let mut result = 0usize;
    // SAFETY: bounded synchronous call; never waits on a hung window.
    unsafe { SendMessageTimeoutW(w, msg, wparam, lparam, SMTO_ABORTIFHUNG, 1000, &mut result) };
}

/// Title "Fruitcraft" and Fruitcraft's icon instead of Solar2D's.
fn set_title_and_icon(w: HWND, icons: &Icons) {
    if window_title(w) != "Fruitcraft" {
        let title = wide("Fruitcraft");
        send_bounded(w, WM_SETTEXT, 0, title.as_ptr() as LPARAM);
    }
    if !icons.big.is_null() {
        send_bounded(w, WM_SETICON, ICON_BIG as usize, icons.big as LPARAM);
    }
    if !icons.small.is_null() {
        send_bounded(w, WM_SETICON, ICON_SMALL as usize, icons.small as LPARAM);
    }
    logf!("engine window: title and icon set");
}

const FRAME: isize = (WS_CAPTION | WS_THICKFRAME) as isize;

fn has_frame(w: HWND) -> bool {
    // SAFETY: plain queries; a stale handle answers 0.
    unsafe { IsIconic(w) == 0 && GetWindowLongPtrW(w, GWL_STYLE) & FRAME != 0 }
}

fn monitor_rects(w: HWND) -> (Rect, Rect) {
    // SAFETY: zeroed POD with its size set, filled by the API.
    unsafe {
        let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if mon.is_null() || GetMonitorInfoW(mon, &mut mi) == 0 {
            let a = sys::work_area();
            return (a, a);
        }
        let r = |r: RECT| Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
        (r(mi.rcMonitor), r(mi.rcWork))
    }
}

/// Removes the title bar and frame and puts the window where `mode` wants
/// it. Asynchronous: nothing here can block on a hung engine.
fn place_window(w: HWND, mode: WindowMode, scale: u32) {
    // SAFETY: style changes and an asynchronous SetWindowPos on the engine's
    // top-level window; all of them tolerate a stale handle.
    unsafe {
        if IsZoomed(w) != 0 {
            ShowWindowAsync(w, SW_RESTORE);
        }
        let style = GetWindowLongPtrW(w, GWL_STYLE);
        let borderless =
            (style & !(FRAME | WS_MAXIMIZEBOX as isize | WS_MAXIMIZE as isize)) | WS_POPUP as isize;
        SetWindowLongPtrW(w, GWL_STYLE, borderless);
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE);
        let edges =
            (WS_EX_DLGMODALFRAME | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_WINDOWEDGE) as isize;
        SetWindowLongPtrW(w, GWL_EXSTYLE, ex & !edges);
        let (monitor, work) = monitor_rects(w);
        let r = placement::game_rect(mode, scale, monitor, work);
        SetWindowPos(
            w,
            std::ptr::null_mut(),
            r.x,
            r.y,
            r.w,
            r.h,
            SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
        logf!(
            "engine window: borderless {} at {},{} {}x{}",
            mode.as_str(),
            r.x,
            r.y,
            r.w,
            r.h
        );
    }
}
