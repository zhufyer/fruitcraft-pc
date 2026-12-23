//! The picker window.
//!
//! Threading model: all UI state lives in a thread-local `RefCell` owned by
//! the UI thread. Slow work (the server probe, watching the game) runs on
//! worker threads that hand their result back with `PostMessageW` and a boxed
//! payload. Modal things (message boxes) and window destruction run only
//! after the state borrow is released ("deferred" actions), so the window
//! procedure is never re-entered while the state is borrowed.
use super::alert;
use super::engine::{self, LaunchSpec, Outcome};
use super::glprobe;
use super::probe;
use super::sys;
use super::wide::{utf16, wide, wide_os};
use crate::art::{self, Image};
use crate::graphics::{self, GraphicsChoice};
use crate::layout::{self, Hit, Rect, HEIGHT, WIDTH};
use crate::paths::Install;
use crate::server::{self, Resolution, Server, ServerChoice};
use crate::settings::{self, Settings, PROFILE_COUNT};
use crate::{logf, strings};
use std::cell::RefCell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AddFontResourceExW, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, InvalidateRect, SelectObject, SetBkMode,
    SetTextColor, UpdateWindow, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX,
    DT_RIGHT, DT_RTLREADING, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FR_PRIVATE, HBITMAP, HDC,
    HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GetMessageW, GetWindowTextW, IsWindowVisible, LoadCursorW, LoadIconW,
    PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow,
    SetWindowTextW, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, IDC_ARROW, IDC_HAND, MSG,
    SW_HIDE, SW_RESTORE, SW_SHOW, WM_APP, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WNDCLASSEXW,
    WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_EX_RTLREADING, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const CLASS_NAME: &str = "FruitcraftPcLauncher";
const WM_PROBE_DONE: u32 = WM_APP + 1;
const WM_GAME_ENDED: u32 = WM_APP + 2;
const WM_KEY_ACTION: u32 = WM_APP + 3;
const WM_MOUSELEAVE: u32 = 0x02A3;
const EM_LIMITTEXT: u32 = 0x00C5;
const ES_RIGHT: u32 = 0x0002;
const ES_AUTOHSCROLL: u32 = 0x0080;

/// Probe timeout per request.
const PROBE_TIMEOUT_MS: i32 = 5000;
/// An engine exit with an error code sooner than this is reported as a crash.
const EARLY_EXIT_SECS: u64 = 30;

pub struct Context {
    pub install: Install,
    pub settings: Settings,
    pub log_dir: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Idle,
    Probing,
    Playing,
}

/// Result of the start-up checks (server probe + OpenGL check).
struct Probed {
    resolution: Resolution,
    software_gl: bool,
}

/// Work done after the state borrow is released.
enum Deferred {
    Alert(alert::Kind, String),
    ConfirmLaunch(Resolution),
    Close,
}

struct Fonts {
    title: HFONT,
    body: HFONT,
    button: HFONT,
    small: HFONT,
    edit: HFONT,
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.title, self.body, self.button, self.small, self.edit] {
            if !f.is_null() {
                // SAFETY: fonts we created and no longer select anywhere.
                unsafe { DeleteObject(f as HGDIOBJ) };
            }
        }
    }
}

/// Off-screen 32-bit DIB the frame is composed in.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
}

impl Canvas {
    fn new(reference: HDC) -> Option<Canvas> {
        // SAFETY: zeroed POD, then filled in.
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: WIDTH,
            biHeight: -HEIGHT, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        // SAFETY: standard memory-DC + DIB section setup, every result checked.
        unsafe {
            let dc = CreateCompatibleDC(reference);
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                reference,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap as HGDIOBJ);
            Some(Canvas {
                dc,
                bitmap,
                old,
                bits: bits as *mut u32,
            })
        }
    }

    fn put(&mut self, img: &Image) {
        debug_assert_eq!(img.px.len(), (WIDTH * HEIGHT) as usize);
        // SAFETY: the DIB holds exactly WIDTH*HEIGHT 32-bit pixels.
        unsafe { std::ptr::copy_nonoverlapping(img.px.as_ptr(), self.bits, img.px.len()) };
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: undo Canvas::new in reverse order.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap as HGDIOBJ);
            DeleteDC(self.dc);
        }
    }
}

struct Ui {
    hwnd: HWND,
    edit: HWND,
    ctx: Context,
    phase: Phase,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    tracking_mouse: bool,
    status: String,
    background: Image,
    frame: Image,
    canvas: Option<Canvas>,
    fonts: Fonts,
    /// Software OpenGL decided for the current start.
    software_gl: bool,
    /// Server of the running / last session (for the automatic restart).
    last_server: Option<Server>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

/// Runs `f` on the UI state if it is not already borrowed.
fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|cell| match cell.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().map(f),
        Err(_) => None,
    })
}

// ------------------------------------------------------------------ entry

pub fn run(ctx: Context) -> i32 {
    let background = build_background(&ctx.install.data_dir);
    let fonts = load_fonts(&ctx.install.data_dir);
    let Some(hwnd) = create_window() else {
        alert::error(
            std::ptr::null_mut(),
            &strings::internal_error("CreateWindowExW failed"),
        );
        return 1;
    };
    let edit = create_edit(hwnd, fonts.edit);
    let initial_name = ctx
        .settings
        .display_name(ctx.settings.selected)
        .unwrap_or("")
        .to_string();
    UI.with(|cell| {
        *cell.borrow_mut() = Some(Ui {
            hwnd,
            edit,
            ctx,
            phase: Phase::Idle,
            hover: None,
            pressed: None,
            tracking_mouse: false,
            status: strings::HINT.to_string(),
            frame: background.clone(),
            background,
            canvas: None,
            fonts,
            software_gl: false,
            last_server: None,
        })
    });
    set_text(edit, &initial_name);
    // SAFETY: hwnd is our freshly created window.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
    }
    logf!("picker shown");
    message_loop(hwnd, edit);
    UI.with(|cell| cell.borrow_mut().take());
    0
}

/// Brings an already running launcher to the front. False when it has no
/// visible picker (a game session is running).
pub fn activate_existing() -> bool {
    let class = wide(CLASS_NAME);
    // SAFETY: class name is NUL-terminated.
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    // SAFETY: hwnd checked for null; the calls tolerate a stale handle.
    if hwnd.is_null() || unsafe { IsWindowVisible(hwnd) } == 0 {
        return false;
    }
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
    true
}

fn message_loop(hwnd: HWND, edit: HWND) {
    // SAFETY: standard Win32 message loop with a zeroed MSG.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let r = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if r == 0 || r == -1 {
            break;
        }
        if msg.message == WM_KEYDOWN {
            let key = msg.wParam as u16;
            let in_edit = msg.hwnd == edit;
            let ours = key == VK_RETURN
                || key == VK_ESCAPE
                || (!in_edit && (key == VK_LEFT || key == VK_RIGHT));
            if ours {
                unsafe { PostMessageW(hwnd, WM_KEY_ACTION, key as WPARAM, 0) };
                continue;
            }
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ------------------------------------------------------------------ window creation

fn create_window() -> Option<HWND> {
    // SAFETY: plain Win32 class registration + window creation; all strings
    // are NUL-terminated and live across the calls.
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class = wide(CLASS_NAME);
        let icon = LoadIconW(hinst, 1 as *const u16); // resource id 1 (res/app.rc)
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: icon,
        };
        if RegisterClassExW(&wc) == 0 {
            logf!("RegisterClassExW failed");
            return None;
        }
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: WIDTH,
            bottom: HEIGHT,
        };
        AdjustWindowRectEx(&mut r, style, 0, WS_EX_APPWINDOW);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let area = sys::work_area();
        let x = area.x + (area.w - w).max(0) / 2;
        let y = area.y + (area.h - h).max(0) / 2;
        let title = wide(strings::APP);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            style,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        (!hwnd.is_null()).then_some(hwnd)
    }
}

fn create_edit(parent: HWND, font: HFONT) -> HWND {
    let r = layout::NAME_EDIT;
    let class = wide("EDIT");
    // SAFETY: child control creation; strings live across the call.
    unsafe {
        let edit = CreateWindowExW(
            WS_EX_RTLREADING,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_RIGHT | ES_AUTOHSCROLL,
            r.x + 10,
            r.y + 5,
            r.w - 20,
            r.h - 8,
            parent,
            std::ptr::null_mut(),
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
        if !edit.is_null() {
            SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(edit, EM_LIMITTEXT, settings::MAX_NAME_CHARS as WPARAM, 0);
        }
        edit
    }
}

fn set_text(hwnd: HWND, text: &str) {
    if hwnd.is_null() {
        return;
    }
    let w = wide(text);
    // SAFETY: hwnd is our edit control; w is NUL-terminated.
    unsafe { SetWindowTextW(hwnd, w.as_ptr()) };
}

fn get_text(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    // SAFETY: buf is writable for its length.
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    settings::clean_name(&String::from_utf16_lossy(&buf[..n.max(0) as usize]))
}

// ------------------------------------------------------------------ art and fonts

fn build_background(data: &Path) -> Image {
    let mut bg = Image::new(WIDTH, HEIGHT, 0xFF16_212B);
    let splash = data.join("Assets-SD").join("Splash");
    let picked = ["FC-SplashBackground@2x.png", "FC-SplashBackground.png"]
        .iter()
        .map(|f| splash.join(f))
        .find(|p| p.is_file());
    match picked.map(|p| art::load_png(&p)) {
        Some(Ok(img)) => {
            bg = art::cover(&img, WIDTH, HEIGHT);
            art::darken(&mut bg, 45);
        }
        Some(Err(e)) => logf!("splash art: {e}"),
        None => logf!("splash art not found in {}", splash.display()),
    }
    // Persian logo (F), English (E) as fallback
    let logo = [
        "Fruit-Craft-F@2x.png",
        "Fruit-Craft-F.png",
        "Fruit-Craft-E@2x.png",
    ]
    .iter()
    .map(|f| splash.join(f))
    .find(|p| p.is_file());
    match logo.map(|p| art::load_png(&p)) {
        Some(Ok(img)) => {
            let l = art::fit_height(&img, layout::LOGO.h);
            art::draw_over(&mut bg, &l, (WIDTH - l.w) / 2, layout::LOGO.y);
        }
        Some(Err(e)) => logf!("logo: {e}"),
        None => logf!("logo not found"),
    }
    bg
}

fn load_fonts(data: &Path) -> Fonts {
    let files = [
        ("Quadon Soltan Bold", data.join("QuadonSoltanBold.ttf")),
        ("Vazirmatn", data.join("fonts").join("Vazir-Regular.ttf")),
    ];
    let mut loaded = Vec::new();
    for (face, path) in &files {
        let w = wide_os(path.as_os_str());
        // SAFETY: NUL-terminated path; FR_PRIVATE keeps the font to this process.
        let n = unsafe { AddFontResourceExW(w.as_ptr(), FR_PRIVATE, std::ptr::null()) };
        logf!(
            "font {} ({}): {}",
            face,
            path.display(),
            if n > 0 { "loaded" } else { "NOT loaded" }
        );
        if n > 0 {
            loaded.push(*face);
        }
    }
    let face = |want: &'static str| {
        if loaded.contains(&want) {
            want
        } else {
            "Tahoma"
        }
    };
    Fonts {
        title: make_font(face("Quadon Soltan Bold"), 22, 400),
        button: make_font(face("Quadon Soltan Bold"), 25, 400),
        body: make_font(face("Vazirmatn"), 18, 400),
        small: make_font(face("Vazirmatn"), 14, 400),
        edit: make_font(face("Vazirmatn"), 17, 400),
    }
}

fn make_font(face: &str, px: i32, weight: i32) -> HFONT {
    let name = wide(face);
    // SAFETY: NUL-terminated face name.
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            FF_DONTCARE as u32,
            name.as_ptr(),
        )
    }
}

// ------------------------------------------------------------------ painting

const GOLD: u32 = 0xF2D24A;
const WHITE: u32 = 0xFFFFFF;
const MUTED: u32 = 0x9AA8B4;

/// COLORREF is 0x00BBGGRR.
fn colorref(rgb: u32) -> u32 {
    ((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF)
}

impl Ui {
    fn compose(&mut self) {
        let frame = &mut self.frame;
        frame.px.copy_from_slice(&self.background.px);
        let busy = self.phase != Phase::Idle;
        let s = &self.ctx.settings;

        for n in 1..=PROFILE_COUNT {
            let r = layout::card(n);
            let selected = s.selected == n;
            let hovered = self.hover == Some(Hit::Card(n)) && !busy;
            let (fill, alpha) = if selected {
                (0x2A4A6A, 235)
            } else if hovered {
                (0x26425E, 225)
            } else {
                (0x1E2C3A, 205)
            };
            art::fill_round_rect(frame, Rect::new(r.x, r.y, r.w, r.h), 18, fill, alpha);
            if selected {
                art::stroke_round_rect(frame, Rect::new(r.x, r.y, r.w, r.h), 18, 3, 0xFFD24A, 255);
            } else if hovered {
                art::stroke_round_rect(frame, Rect::new(r.x, r.y, r.w, r.h), 18, 2, 0xD8E4F0, 200);
            } else {
                art::stroke_round_rect(frame, Rect::new(r.x, r.y, r.w, r.h), 18, 1, 0x6E7C8A, 200);
            }
            let avatar = avatar_rect(r);
            let color = if s.is_created(n) { 0x3D7EBF } else { 0x4A5A68 };
            art::fill_round_rect(
                frame,
                Rect::new(avatar.x, avatar.y, avatar.w, avatar.h),
                avatar.w / 2,
                color,
                255,
            );
        }

        for (hit, base, hot) in [
            (Hit::Start, 0x2FA84F, 0x39C05C),
            (Hit::Create, 0x2E86C1, 0x3D9BD6),
            (Hit::Quit, 0xC0392B, 0xD94A3A),
        ] {
            let r = layout::button(hit);
            let active = !busy && (self.hover == Some(hit) || self.pressed == Some(hit));
            let alpha = if busy && hit != Hit::Quit { 110 } else { 255 };
            art::fill_round_rect(
                frame,
                Rect::new(r.x, r.y, r.w, r.h),
                16,
                if active { hot } else { base },
                alpha,
            );
            art::fill_round_rect(
                frame,
                Rect::new(r.x + 3, r.y + 3, r.w - 6, r.h / 2 - 3),
                13,
                0xFFFFFF,
                30,
            );
        }

        let e = layout::NAME_EDIT;
        art::fill_round_rect(frame, Rect::new(e.x, e.y, e.w, e.h), 10, 0xFFFFFF, 255);

        for choice in ServerChoice::ALL {
            let r = layout::server_pill(choice);
            let on = s.server == choice;
            let hovered = self.hover == Some(Hit::Server(choice)) && !busy;
            let fill = if on {
                0x2F6FD0
            } else if hovered {
                0xFFFFFF
            } else {
                0xE8EEF7
            };
            art::fill_round_rect(
                frame,
                Rect::new(r.x, r.y, r.w, r.h),
                r.h / 2,
                fill,
                if on { 255 } else { 235 },
            );
        }
    }

    fn compose_graphics(&mut self) {
        let r = layout::GRAPHICS;
        let busy = self.phase != Phase::Idle;
        let on = self.ctx.settings.graphics == GraphicsChoice::Software;
        let hovered = self.hover == Some(Hit::Graphics) && !busy;
        let fill = if on {
            0xD08A2F
        } else if hovered {
            0x3A4E62
        } else {
            0x26323E
        };
        art::fill_round_rect(
            &mut self.frame,
            Rect::new(r.x, r.y, r.w, r.h),
            r.h / 2,
            fill,
            225,
        );
    }

    fn paint(&mut self) {
        // SAFETY: zeroed PAINTSTRUCT filled by BeginPaint; every GDI object
        // selected below is restored before EndPaint.
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            if hdc.is_null() {
                return;
            }
            if self.canvas.is_none() {
                self.canvas = Canvas::new(hdc);
            }
            self.compose();
            self.compose_graphics();
            if let Some(canvas) = self.canvas.as_mut() {
                canvas.put(&self.frame);
                let dc = canvas.dc;
                self.draw_texts(dc);
                BitBlt(hdc, 0, 0, WIDTH, HEIGHT, dc, 0, 0, SRCCOPY);
            }
            EndPaint(self.hwnd, &ps);
        }
    }

    fn draw_texts(&self, dc: HDC) {
        let s = &self.ctx.settings;
        let f = &self.fonts;
        text(
            dc,
            f.body,
            strings::SUBTITLE,
            layout::SUBTITLE,
            WHITE,
            DT_CENTER,
        );
        for n in 1..=PROFILE_COUNT {
            let r = layout::card(n);
            text(
                dc,
                f.title,
                &strings::profile_title(n),
                Rect::new(r.x, r.y + 8, r.w, 34),
                GOLD,
                DT_CENTER,
            );
            let name = s.display_name(n);
            let initial: String = name
                .and_then(|n| n.chars().next())
                .map(String::from)
                .unwrap_or_default();
            text(dc, f.body, &initial, avatar_rect(r), WHITE, DT_CENTER);
            let (label, color) = match name {
                Some(n) => (n.to_string(), WHITE),
                None if s.is_created(n) => (strings::profile_title(n), WHITE),
                None => (strings::EMPTY.to_string(), MUTED),
            };
            text(
                dc,
                f.body,
                &label,
                Rect::new(r.x + 8, r.y + 98, r.w - 16, 32),
                color,
                DT_CENTER,
            );
        }
        for (hit, label) in [
            (Hit::Start, strings::START),
            (Hit::Create, strings::CREATE),
            (Hit::Quit, strings::QUIT),
        ] {
            let r = layout::button(hit);
            let dy = if self.pressed == Some(hit) { 1 } else { 0 };
            text(
                dc,
                f.button,
                label,
                Rect::new(r.x, r.y + dy, r.w, r.h),
                WHITE,
                DT_CENTER,
            );
        }
        text(
            dc,
            f.body,
            strings::NAME_LABEL,
            layout::NAME_LABEL,
            WHITE,
            DT_RIGHT,
        );
        text(
            dc,
            f.body,
            strings::SERVER_LABEL,
            layout::SERVER_LABEL,
            WHITE,
            DT_RIGHT,
        );
        for (choice, label) in [
            (ServerChoice::Iran, strings::SERVER_IRAN),
            (ServerChoice::Auto, strings::SERVER_AUTO),
            (ServerChoice::Global, strings::SERVER_GLOBAL),
        ] {
            let color = if s.server == choice { WHITE } else { 0x20304A };
            text(
                dc,
                f.small,
                label,
                layout::server_pill(choice),
                color,
                DT_CENTER,
            );
        }
        let graphics_label = match s.graphics {
            GraphicsChoice::Auto => strings::GRAPHICS_AUTO,
            GraphicsChoice::Software => strings::GRAPHICS_SOFTWARE,
        };
        text(
            dc,
            f.small,
            graphics_label,
            layout::GRAPHICS,
            WHITE,
            DT_CENTER,
        );
        text(
            dc,
            f.small,
            &self.status,
            layout::STATUS,
            0xD0D8E0,
            DT_CENTER,
        );
    }
}

fn avatar_rect(card: Rect) -> Rect {
    Rect::new(card.x + card.w / 2 - 22, card.y + 46, 44, 44)
}

/// Draws one line of (logical-order) text; Windows shapes and orders it.
fn text(dc: HDC, font: HFONT, s: &str, r: Rect, rgb: u32, align: u32) {
    if s.is_empty() {
        return;
    }
    let mut buf = utf16(s);
    let mut rc = RECT {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    };
    // SAFETY: dc is our memory DC; the previous font is restored.
    unsafe {
        let old = SelectObject(dc, font as HGDIOBJ);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, colorref(rgb));
        DrawTextW(
            dc,
            buf.as_mut_ptr(),
            buf.len() as i32,
            &mut rc,
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_RTLREADING | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
    }
}

// ------------------------------------------------------------------ behaviour

impl Ui {
    fn invalidate(&self) {
        // SAFETY: our window.
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
    }

    fn set_status(&mut self, s: &str) {
        self.status = s.to_string();
        self.invalidate();
    }

    fn set_busy(&mut self, phase: Phase) {
        self.phase = phase;
        // SAFETY: our edit control.
        unsafe { EnableWindow(self.edit, (phase == Phase::Idle) as i32) };
        self.invalidate();
    }

    /// Saves a typed name for an existing profile (switching away / quitting).
    fn commit_typed_name(&mut self) {
        let n = self.ctx.settings.selected;
        let typed = get_text(self.edit);
        if self.ctx.settings.is_created(n)
            && !typed.is_empty()
            && self.ctx.settings.display_name(n) != Some(typed.as_str())
        {
            if let Err(e) = self.ctx.settings.save_profile(n, &typed) {
                logf!("saving profile {n}: {e}");
            }
        }
    }

    fn select(&mut self, n: usize) {
        if let Err(e) = self.ctx.settings.save_selected(n) {
            logf!("saving selected profile: {e}");
        }
        let name = self.ctx.settings.display_name(n).unwrap_or("").to_string();
        set_text(self.edit, &name);
        self.invalidate();
    }

    fn action(&mut self, hit: Hit) -> Vec<Deferred> {
        if self.phase != Phase::Idle && hit != Hit::Quit {
            return Vec::new();
        }
        logf!("action {:?}", hit);
        match hit {
            Hit::Card(n) => {
                self.commit_typed_name();
                self.select(n);
            }
            Hit::Server(choice) => {
                if let Err(e) = self.ctx.settings.save_server(choice) {
                    logf!("saving server choice: {e}");
                }
                self.invalidate();
            }
            Hit::Graphics => {
                let next = self.ctx.settings.graphics.toggled();
                if let Err(e) = self.ctx.settings.save_graphics(next) {
                    logf!("saving graphics choice: {e}");
                }
                logf!("graphics choice: {}", next.as_str());
                self.invalidate();
            }
            Hit::Create => {
                let Some(n) = self.ctx.settings.first_free() else {
                    return vec![Deferred::Alert(
                        alert::Kind::Info,
                        strings::ALL_PROFILES_EXIST.into(),
                    )];
                };
                let mut name = get_text(self.edit);
                if name.is_empty()
                    || self.ctx.settings.display_name(self.ctx.settings.selected)
                        == Some(name.as_str())
                {
                    name = strings::profile_title(n);
                }
                if let Err(e) = self.ctx.settings.save_profile(n, &name) {
                    logf!("creating profile {n}: {e}");
                    return vec![Deferred::Alert(
                        alert::Kind::Error,
                        strings::internal_error(&e.to_string()),
                    )];
                }
                logf!("profile {n} created");
                self.select(n);
                // SAFETY: our edit control.
                unsafe { SetFocus(self.edit) };
            }
            Hit::Start => return self.start(),
            Hit::Quit => {
                self.commit_typed_name();
                return vec![Deferred::Close];
            }
        }
        Vec::new()
    }

    fn start(&mut self) -> Vec<Deferred> {
        let n = self.ctx.settings.selected;
        let typed = get_text(self.edit);
        let name = if typed.is_empty() {
            self.ctx
                .settings
                .display_name(n)
                .map(str::to_string)
                .unwrap_or_else(|| strings::profile_title(n))
        } else {
            typed
        };
        if !self.ctx.settings.is_created(n)
            || self.ctx.settings.display_name(n) != Some(name.as_str())
        {
            if let Err(e) = self.ctx.settings.save_profile(n, &name) {
                logf!("saving profile {n}: {e}");
            }
        }
        let _ = self.ctx.settings.save_selected(n);
        set_text(self.edit, &name);

        let choice = self.ctx.settings.server;
        logf!("start: profile {n}, server choice {}", choice.as_str());
        self.set_busy(Phase::Probing);
        self.set_status(strings::STATUS_PROBING);
        let hwnd = self.hwnd as isize;
        let graphics_choice = self.ctx.settings.graphics;
        let softgl_available = self.ctx.install.softgl_exe.is_some();
        std::thread::spawn(move || {
            let gl = if graphics_choice == GraphicsChoice::Auto && softgl_available {
                let gl = glprobe::probe();
                match &gl {
                    Some(i) => logf!(
                        "system OpenGL: '{}' / '{}' / '{}' (adequate: {})",
                        i.version,
                        i.renderer,
                        i.vendor,
                        graphics::adequate(i)
                    ),
                    None => logf!("system OpenGL: no context could be created"),
                }
                gl
            } else {
                None
            };
            let software_gl =
                graphics::use_software(graphics_choice, softgl_available, gl.as_ref());
            logf!(
                "graphics: choice {}, software OpenGL engine {}",
                graphics_choice.as_str(),
                software_gl
            );
            let clock_in_iran = sys::clock_in_iran();
            let resolution = match choice {
                ServerChoice::Auto => {
                    let (iran, global) = probe::probe_both(PROBE_TIMEOUT_MS);
                    server::resolve(choice, clock_in_iran, |s| {
                        if s == Server::Iran {
                            iran
                        } else {
                            global
                        }
                    })
                }
                _ => server::resolve(choice, clock_in_iran, |s| {
                    probe::https_reachable(s.host(), PROBE_TIMEOUT_MS)
                }),
            };
            logf!("server: {:?} (clock in Iran: {clock_in_iran})", resolution);
            post_box(
                hwnd as HWND,
                WM_PROBE_DONE,
                Box::new(Probed {
                    resolution,
                    software_gl,
                }),
            );
        });
        Vec::new()
    }

    fn on_probe_done(&mut self, p: Probed) -> Vec<Deferred> {
        if self.phase != Phase::Probing {
            return Vec::new();
        }
        self.software_gl = p.software_gl;
        let r = p.resolution;
        if r.reachable {
            self.launch(r.server)
        } else {
            vec![Deferred::ConfirmLaunch(r)]
        }
    }

    fn launch(&mut self, server: Server) -> Vec<Deferred> {
        let spec = LaunchSpec {
            install: &self.ctx.install,
            profile: self.ctx.settings.selected,
            server,
            log_dir: &self.ctx.log_dir,
            software_gl: self.software_gl,
        };
        self.last_server = Some(server);
        let child = match engine::spawn(&spec) {
            Ok(c) => c,
            Err(e) => {
                logf!("engine start failed: {e}");
                self.set_busy(Phase::Idle);
                self.set_status(strings::HINT);
                return vec![Deferred::Alert(
                    alert::Kind::Error,
                    strings::engine_start_failed(&e.to_string()),
                )];
            }
        };
        self.set_busy(Phase::Playing);
        self.set_status(if self.software_gl {
            strings::STATUS_SOFTWARE_GL
        } else {
            strings::STATUS_STARTING
        });
        // SAFETY: our window. Hidden while the game runs; shown again afterwards.
        unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        let hwnd = self.hwnd as isize;
        let log_dir = self.ctx.log_dir.display().to_string();
        std::thread::spawn(move || {
            let outcome = engine::supervise(child, || {
                alert::warning(std::ptr::null_mut(), &strings::game_hung(&log_dir))
            });
            post_box(hwnd as HWND, WM_GAME_ENDED, Box::new(outcome));
        });
        Vec::new()
    }

    fn on_game_ended(&mut self, o: Outcome) -> Vec<Deferred> {
        self.set_busy(Phase::Idle);
        self.set_status(strings::STATUS_ENDED);
        // SAFETY: our window.
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
            SetForegroundWindow(self.hwnd);
        }
        logf!(
            "session ended (code {:?}, {} s, window seen: {}) - back to the picker",
            o.exit_code,
            o.ran_for.as_secs(),
            o.window_seen
        );
        if o.gl_error {
            if !self.software_gl && self.ctx.install.softgl_exe.is_some() {
                // the driver claimed OpenGL 2.1 but the runtime refused it:
                // remember "safe graphics" and start again right away
                logf!("OpenGL refused by the runtime: switching to software OpenGL and restarting");
                if let Err(e) = self.ctx.settings.save_graphics(GraphicsChoice::Software) {
                    logf!("saving graphics choice: {e}");
                }
                self.software_gl = true;
                if let Some(server) = self.last_server {
                    return self.launch(server);
                }
            }
            return vec![Deferred::Alert(
                alert::Kind::Error,
                strings::graphics_unsupported(&self.ctx.log_dir.display().to_string()),
            )];
        }
        let failed = o.exit_code != Some(0);
        if failed && o.ran_for.as_secs() < EARLY_EXIT_SECS {
            let code = o.exit_code.unwrap_or(-1);
            return vec![Deferred::Alert(
                alert::Kind::Error,
                strings::game_crashed(code, &self.ctx.log_dir.display().to_string()),
            )];
        }
        Vec::new()
    }

    fn on_key(&mut self, key: u16) -> Vec<Deferred> {
        match key {
            k if k == VK_RETURN => self.action(Hit::Start),
            k if k == VK_ESCAPE => self.action(Hit::Quit),
            k if (k == VK_LEFT || k == VK_RIGHT) && self.phase == Phase::Idle => {
                let next = layout::next_profile(self.ctx.settings.selected, k == VK_LEFT);
                self.action(Hit::Card(next))
            }
            _ => Vec::new(),
        }
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        if !self.tracking_mouse {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: valid struct for our window.
            self.tracking_mouse = unsafe { TrackMouseEvent(&mut tme) } != 0;
        }
        let hit = layout::hit_test(x, y);
        if hit != self.hover {
            self.hover = hit;
            self.invalidate();
        }
    }
}

/// Sends a boxed payload to the UI thread; frees it if the window is gone.
fn post_box<T>(hwnd: HWND, msg: u32, payload: Box<T>) {
    let ptr = Box::into_raw(payload);
    // SAFETY: on success the receiver takes ownership with Box::from_raw.
    if unsafe { PostMessageW(hwnd, msg, 0, ptr as LPARAM) } == 0 {
        // SAFETY: not delivered, so we still own it.
        drop(unsafe { Box::from_raw(ptr) });
    }
}

fn run_deferred(hwnd: HWND, list: Vec<Deferred>) {
    for d in list {
        match d {
            Deferred::Alert(kind, text) => alert::show(hwnd, kind, &text),
            Deferred::ConfirmLaunch(r) => {
                let go = alert::confirm(
                    hwnd,
                    &strings::server_unreachable(r.server.host()),
                    strings::BTN_RUN_ANYWAY,
                    strings::BTN_BACK,
                );
                logf!(
                    "server {} unreachable; player chose {}",
                    r.server.host(),
                    if go { "to start anyway" } else { "to go back" }
                );
                let more = with_ui(|ui| {
                    if go {
                        ui.launch(r.server)
                    } else {
                        ui.set_busy(Phase::Idle);
                        ui.set_status(strings::HINT);
                        Vec::new()
                    }
                })
                .unwrap_or_default();
                run_deferred(hwnd, more);
            }
            Deferred::Close => {
                // SAFETY: our window; WM_DESTROY posts the quit message.
                unsafe { DestroyWindow(hwnd) };
            }
        }
    }
}

fn xy(lparam: LPARAM) -> (i32, i32) {
    (
        (lparam & 0xFFFF) as i16 as i32,
        ((lparam >> 16) & 0xFFFF) as i16 as i32,
    )
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut deferred = Vec::new();
    let handled: Option<LRESULT> = match msg {
        WM_PAINT => with_ui(|ui| {
            ui.paint();
            0
        }),
        WM_ERASEBKGND => Some(1),
        WM_MOUSEMOVE => with_ui(|ui| {
            let (x, y) = xy(lparam);
            ui.on_mouse_move(x, y);
            0
        }),
        WM_MOUSELEAVE => with_ui(|ui| {
            ui.tracking_mouse = false;
            if ui.hover.take().is_some() {
                ui.invalidate();
            }
            0
        }),
        WM_SETCURSOR => {
            with_ui(|ui| ui.hover.is_some() && ui.phase == Phase::Idle).and_then(|hand| {
                hand.then(|| {
                    // SAFETY: system cursor.
                    unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                    1
                })
            })
        }
        WM_LBUTTONDOWN => with_ui(|ui| {
            let (x, y) = xy(lparam);
            ui.pressed = layout::hit_test(x, y);
            // SAFETY: our window.
            unsafe { SetCapture(hwnd) };
            ui.invalidate();
            0
        }),
        WM_LBUTTONUP => with_ui(|ui| {
            let (x, y) = xy(lparam);
            let hit = layout::hit_test(x, y);
            let pressed = ui.pressed.take();
            // SAFETY: releasing our own capture.
            unsafe { ReleaseCapture() };
            ui.invalidate();
            if hit.is_some() && hit == pressed {
                deferred = ui.action(hit.unwrap_or(Hit::Quit));
            }
            0
        }),
        WM_KEY_ACTION => with_ui(|ui| {
            deferred = ui.on_key(wparam as u16);
            0
        }),
        WM_PROBE_DONE => {
            // SAFETY: posted by post_box with a Box<Probed>.
            let r = unsafe { Box::from_raw(lparam as *mut Probed) };
            with_ui(|ui| {
                deferred = ui.on_probe_done(*r);
                0
            })
        }
        WM_GAME_ENDED => {
            // SAFETY: posted by post_box with a Box<Outcome>.
            let o = unsafe { Box::from_raw(lparam as *mut Outcome) };
            with_ui(|ui| {
                deferred = ui.on_game_ended(*o);
                0
            })
        }
        WM_CLOSE => with_ui(|ui| {
            if ui.phase != Phase::Playing {
                ui.commit_typed_name();
                deferred.push(Deferred::Close);
            }
            0
        }),
        WM_DESTROY => {
            // SAFETY: ends the message loop.
            unsafe { PostQuitMessage(0) };
            Some(0)
        }
        _ => None,
    };
    run_deferred(hwnd, deferred);
    // keep keyboard focus useful after clicks on the canvas
    if msg == WM_LBUTTONUP {
        with_ui(|ui| {
            // SAFETY: plain focus query/set on our own windows.
            if ui.phase == Phase::Idle && unsafe { GetFocus() }.is_null() {
                unsafe { SetFocus(ui.hwnd) };
            }
        });
    }
    match handled {
        Some(r) => r,
        // SAFETY: default handling for everything we do not process.
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
