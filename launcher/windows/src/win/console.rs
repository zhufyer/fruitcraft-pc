//! The debug console: a separate window of the launcher that follows the
//! bootstrap's live debug stream (`fruitcraft-debug.log`) while the game
//! runs — requests, responses, value changes, scene changes, errors — with
//! a search filter, pause, clear, copy and save. It stays open while the
//! launcher window itself is hidden during play.
use super::shell;
use super::wide::wide;
use crate::debuglog::{self, Tail};
use crate::{logf, strings};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, SetBkColor, SetTextColor, HBRUSH, HDC, HFONT, HGDIOBJ,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowTextLengthW,
    GetWindowTextW, KillTimer, LoadCursorW, LoadIconW, MoveWindow, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetTimer, SetWindowTextW, ShowWindow, BS_PUSHBUTTON, ES_AUTOHSCROLL,
    ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, IDC_ARROW, SW_RESTORE, SW_SHOW, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFONT, WM_SIZE, WM_TIMER,
    WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_EX_CLIENTEDGE, WS_HSCROLL, WS_OVERLAPPEDWINDOW,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

pub const CLASS_NAME: &str = "FruitcraftDebugConsole";
const TIMER_POLL: usize = 7;
const ID_FILTER: usize = 101;
const ID_PAUSE: usize = 102;
const ID_CLEAR: usize = 103;
const ID_COPY: usize = 104;
const ID_SAVE: usize = 105;
const EN_CHANGE: u32 = 0x0300;
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const BG: u32 = 0x0A0C19;
const TEXT: u32 = 0xE6E9F0;
/// Shown text above this many UTF-16 units is rebuilt from the newest lines.
const MAX_SHOWN: i32 = 1_500_000;

struct Console {
    hwnd: HWND,
    filter: HWND,
    pause: HWND,
    status: HWND,
    view: HWND,
    buttons: Vec<HWND>,
    font: HFONT,
    ui_font: HFONT,
    brush: HBRUSH,
    tail: Tail,
    lines: Vec<String>,
    shown: usize,
    paused: bool,
    filter_text: String,
}

thread_local! {
    static CONSOLE: RefCell<Option<Console>> = const { RefCell::new(None) };
    /// Background brush, outside the RefCell: WM_CTLCOLOR* arrives while the
    /// console state is borrowed (SetWindowTextW paints synchronously).
    static BRUSH: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

fn with<R>(f: impl FnOnce(&mut Console) -> R) -> Option<R> {
    CONSOLE.with(|c| match c.try_borrow_mut() {
        Ok(mut g) => g.as_mut().map(f),
        Err(_) => None,
    })
}

/// Opens the console on `log` (or brings it to the front). `from_start`:
/// show what the file already holds (opened by hand) instead of only what
/// comes next (opened with a new game session).
pub fn open(log: &Path, from_start: bool, ui_font: HFONT) {
    if let Some(h) = with(|c| c.hwnd) {
        // SAFETY: our window.
        unsafe {
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
        return;
    }
    // SAFETY: class registration and child creation with NUL-terminated
    // strings that outlive the calls.
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class = wide(CLASS_NAME);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: LoadIconW(hinst, 1 as *const u16),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: LoadIconW(hinst, 1 as *const u16),
        };
        RegisterClassExW(&wc); // fails harmlessly when already registered
        let title = wide(strings::CONSOLE_TITLE);
        let area = super::sys::work_area();
        let (w, h) = (
            (area.w * 3 / 4).clamp(640, 1100),
            (area.h * 3 / 4).clamp(420, 760),
        );
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            area.x + area.w - w - 16,
            area.y + 16,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            logf!("debug console: CreateWindowExW failed");
            return;
        }
        let child = |class: &str, text: &str, style: u32, ex: u32, id: usize| -> HWND {
            let c = wide(class);
            let t = wide(text);
            let h = CreateWindowExW(
                ex,
                c.as_ptr(),
                t.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                10,
                10,
                hwnd,
                id as _,
                hinst,
                std::ptr::null(),
            );
            SendMessageW(h, WM_SETFONT, ui_font as WPARAM, 1);
            h
        };
        let filter = child(
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            WS_EX_CLIENTEDGE,
            ID_FILTER,
        );
        let pause = child(
            "BUTTON",
            strings::CONSOLE_PAUSE,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            ID_PAUSE,
        );
        let clear = child(
            "BUTTON",
            strings::CONSOLE_CLEAR,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            ID_CLEAR,
        );
        let copy = child(
            "BUTTON",
            strings::CONSOLE_COPY,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            ID_COPY,
        );
        let save = child(
            "BUTTON",
            strings::CONSOLE_SAVE,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            ID_SAVE,
        );
        let status = child("STATIC", "", 0, 0, 0);
        let view = child(
            "EDIT",
            "",
            WS_VSCROLL
                | WS_HSCROLL
                | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32,
            WS_EX_CLIENTEDGE,
            0,
        );
        let font = super::gdi::make_font("Consolas", 14, 400);
        SendMessageW(view, WM_SETFONT, font as WPARAM, 1);
        SendMessageW(view, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        // cue banner (EM_SETCUEBANNER) for the filter box
        let cue = wide(strings::CONSOLE_FILTER_HINT);
        SendMessageW(filter, 0x1501, 1, cue.as_ptr() as LPARAM);
        let brush = CreateSolidBrush(super::gdi::colorref(BG));
        BRUSH.with(|b| b.set(brush as isize));
        CONSOLE.with(|c| {
            *c.borrow_mut() = Some(Console {
                hwnd,
                filter,
                pause,
                status,
                view,
                buttons: vec![pause, clear, copy, save],
                font,
                ui_font,
                brush,
                tail: Tail::new(log, !from_start),
                lines: Vec::new(),
                shown: 0,
                paused: false,
                filter_text: String::new(),
            })
        });
        layout(hwnd);
        with(|c| {
            c.poll();
            if c.lines.is_empty() {
                set_text(c.view, strings::CONSOLE_WAITING);
            }
            c.update_status();
        });
        SetTimer(hwnd, TIMER_POLL, 300, None);
        ShowWindow(hwnd, SW_SHOW);
        logf!("debug console opened on {}", log.display());
    }
}

/// Closes the console (the launcher exits).
pub fn close() {
    if let Some(h) = with(|c| c.hwnd) {
        // SAFETY: our window.
        unsafe { DestroyWindow(h) };
    }
}

fn set_text(h: HWND, s: &str) {
    let w = wide(s);
    // SAFETY: NUL-terminated text for our control.
    unsafe { SetWindowTextW(h, w.as_ptr()) };
}

fn get_text(h: HWND) -> String {
    // SAFETY: buffer sized from the control's length.
    unsafe {
        let n = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..got])
    }
}

impl Console {
    fn visible(&self) -> Vec<&String> {
        self.lines
            .iter()
            .filter(|l| debuglog::matches(l, &self.filter_text))
            .collect()
    }

    fn rebuild(&mut self) {
        let shown = self.visible();
        let start = shown.len().saturating_sub(5000);
        let text: String = shown[start..].iter().map(|l| format!("{l}\r\n")).collect();
        self.shown = shown.len();
        set_text(self.view, &text);
        self.scroll_end();
    }

    fn scroll_end(&self) {
        // SAFETY: our edit control.
        unsafe {
            let n = GetWindowTextLengthW(self.view);
            SendMessageW(self.view, EM_SETSEL, n as WPARAM, n as LPARAM);
            SendMessageW(self.view, 0x00B7 /* EM_SCROLLCARET */, 0, 0);
        }
    }

    fn poll(&mut self) {
        let new = self.tail.poll();
        if new.is_empty() {
            return;
        }
        let first = self.lines.is_empty();
        let formatted: Vec<String> = new.iter().map(|l| debuglog::format_line(l)).collect();
        self.lines.extend(formatted.iter().cloned());
        if self.lines.len() > debuglog::MAX_LINES {
            let cut = self.lines.len() - debuglog::MAX_LINES;
            self.lines.drain(..cut);
        }
        if self.paused {
            self.update_status();
            return;
        }
        // SAFETY: our edit control.
        let long = unsafe { GetWindowTextLengthW(self.view) } > MAX_SHOWN;
        if first || long {
            self.rebuild();
        } else {
            let add: String = formatted
                .iter()
                .filter(|l| debuglog::matches(l, &self.filter_text))
                .map(|l| format!("{l}\r\n"))
                .collect();
            if !add.is_empty() {
                self.shown += add.matches("\r\n").count();
                let w = wide(&add);
                // SAFETY: our edit control; w is NUL-terminated.
                unsafe {
                    let n = GetWindowTextLengthW(self.view);
                    SendMessageW(self.view, EM_SETSEL, n as WPARAM, n as LPARAM);
                    SendMessageW(self.view, EM_REPLACESEL, 0, w.as_ptr() as LPARAM);
                }
            }
        }
        self.update_status();
    }

    fn update_status(&self) {
        let s = format!(
            "{} / {}{}  ·  {}",
            self.shown,
            self.lines.len(),
            if self.paused { "  ·  ⏸" } else { "" },
            self.tail.path().display()
        );
        set_text(self.status, &s);
    }

    fn command(&mut self, id: usize, code: u32) {
        match id {
            ID_FILTER if code == EN_CHANGE => {
                self.filter_text = get_text(self.filter);
                self.rebuild();
                self.update_status();
            }
            ID_PAUSE => {
                self.paused = !self.paused;
                set_text(
                    self.pause,
                    if self.paused {
                        strings::CONSOLE_RESUME
                    } else {
                        strings::CONSOLE_PAUSE
                    },
                );
                if !self.paused {
                    self.rebuild();
                }
                self.update_status();
            }
            ID_CLEAR => {
                self.lines.clear();
                self.shown = 0;
                set_text(self.view, "");
                self.update_status();
            }
            ID_COPY => {
                let text: String = self.visible().iter().map(|l| format!("{l}\r\n")).collect();
                shell::copy_text(self.hwnd, &text);
            }
            ID_SAVE => {
                let name = format!(
                    "fruitcraft-debug-{}.log",
                    crate::log::timestamp_utc(std::time::SystemTime::now())
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .take(14)
                        .collect::<String>()
                );
                if let Some(p) = shell::save_file_dialog_for(self.hwnd, &name, "Log (*.log)", "log")
                {
                    let text: String = self.visible().iter().map(|l| format!("{l}\r\n")).collect();
                    match std::fs::write(&p, text) {
                        Ok(()) => logf!("debug console saved to {}", p.display()),
                        Err(e) => logf!("debug console save {}: {e}", p.display()),
                    }
                }
            }
            _ => {}
        }
    }
}

fn layout(hwnd: HWND) {
    let mut rc = windows_sys::Win32::Foundation::RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: valid out pointer for our window.
    unsafe { GetClientRect(hwnd, &mut rc) };
    let (w, h) = (rc.right, rc.bottom);
    with(|c| {
        // SAFETY: our child windows.
        unsafe {
            let bw = 92;
            let mut x = w - 8 - bw;
            for b in c.buttons.iter().rev() {
                MoveWindow(*b, x, 8, bw, 30, 1);
                x -= bw + 6;
            }
            let avail = x + bw - 8;
            let fw = (avail / 2).clamp(120, 420);
            MoveWindow(c.filter, 8, 8, fw, 30, 1);
            let fx = 8 + fw + 10;
            MoveWindow(c.status, fx, 14, (avail - fx).max(0), 22, 1);
            MoveWindow(c.view, 8, 46, (w - 16).max(10), (h - 54).max(10), 1);
        }
    });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            layout(hwnd);
            0
        }
        WM_TIMER if wparam == TIMER_POLL => {
            with(|c| c.poll());
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            with(|c| c.command(id, code));
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = wparam as HDC;
            // SAFETY: the control's DC for this paint.
            unsafe {
                SetTextColor(dc, super::gdi::colorref(TEXT));
                SetBkColor(dc, super::gdi::colorref(BG));
            }
            BRUSH.with(|b| b.get()) as LRESULT
        }
        0x0014 /* WM_ERASEBKGND */ => {
            let dc = wparam as HDC;
            let mut rc = windows_sys::Win32::Foundation::RECT { left: 0, top: 0, right: 0, bottom: 0 };
            // SAFETY: our window's DC and client rect.
            unsafe {
                GetClientRect(hwnd, &mut rc);
                let b = BRUSH.with(|b| b.get());
                if b != 0 {
                    windows_sys::Win32::Graphics::Gdi::FillRect(dc, &rc, b as HBRUSH);
                }
            }
            1
        }
        WM_CLOSE => {
            // SAFETY: our window.
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            // SAFETY: our timer.
            unsafe { KillTimer(hwnd, TIMER_POLL) };
            let gone = CONSOLE.with(|c| c.borrow_mut().take());
            if let Some(c) = gone {
                // SAFETY: GDI objects we created; the window is going away.
                unsafe {
                    DeleteObject(c.font as HGDIOBJ);
                    DeleteObject(c.brush as HGDIOBJ);
                }
                BRUSH.with(|b| b.set(0));
                let _ = c.ui_font; // owned by the launcher
            }
            logf!("debug console closed");
            0
        }
        // SAFETY: default handling.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Where the debug stream of this launcher lives.
pub fn log_path(log_dir: &Path) -> PathBuf {
    log_dir.join(debuglog::FILE)
}
