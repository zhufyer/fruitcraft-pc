//! The launcher window: a borderless dark client in the style of a modern
//! game launcher, laid out right-to-left (see `layout.rs`).
//!
//! Threading model: all UI state lives in a thread-local `RefCell` owned by
//! the UI thread. Slow work (the server probe, watching the game) runs on
//! worker threads that hand their result back with `PostMessageW` and a boxed
//! payload. Modal things (message boxes, file dialogs) and window destruction
//! run only after the state borrow is released ("deferred" actions), so the
//! window procedure is never re-entered while the state is borrowed.
use super::alert;
use super::engine::{self, LaunchSpec, Outcome};
use super::gdi::{self, Canvas, DT_CENTER, DT_LEFT, DT_RIGHT};
use super::glprobe;
use super::probe;
use super::shell;
use super::sys;
use super::wide::wide;
use crate::account::{self, Account};
use crate::art::{self, Image};
use crate::graphics::{self, GraphicsChoice};
use crate::layout::{self, Hit, Rect, Tab, HEIGHT, MAIN_W, WIDTH};
use crate::paths::Install;
use crate::server::{self, Resolution, Server, ServerChoice};
use crate::settings::{self, Settings, WindowMode, MAX_PROFILES, WINDOW_SCALES};
use crate::{logf, strings};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateSolidBrush, DeleteObject, EndPaint, InvalidateRect, ScreenToClient,
    SetBkColor, SetTextColor, UpdateWindow, HBRUSH, HDC, HFONT, HGDIOBJ, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent,
    TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW,
    GetWindowTextW, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowTextW, ShowWindow, TranslateMessage, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW, HTCAPTION,
    HTCLIENT, IDC_ARROW, IDC_HAND, MSG, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WM_APP,
    WM_CLOSE, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_TIMER, WNDCLASSEXW,
    WS_CHILD, WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_EX_RTLREADING, WS_MINIMIZEBOX, WS_POPUP,
    WS_SYSMENU, WS_TABSTOP,
};

const CLASS_NAME: &str = "FruitcraftPcLauncher";
const WM_PROBE_DONE: u32 = WM_APP + 1;
const WM_GAME_ENDED: u32 = WM_APP + 2;
const WM_KEY_ACTION: u32 = WM_APP + 3;
const WM_MOUSELEAVE: u32 = 0x02A3;
const EM_LIMITTEXT: u32 = 0x00C5;
const ES_RIGHT: u32 = 0x0002;
const ES_AUTOHSCROLL: u32 = 0x0080;
const TIMER_FLASH: usize = 1;
/// DWMWCP_ROUND for DWMWA_WINDOW_CORNER_PREFERENCE (Windows 11).
const DWMWCP_ROUND: u32 = 2;

/// Probe timeout per request.
const PROBE_TIMEOUT_MS: i32 = 5000;
/// An engine exit with an error code sooner than this is reported as a crash.
const EARLY_EXIT_SECS: u64 = 30;

// palette
const BG: u32 = 0x0C0E12;
const SIDEBAR_BG: u32 = 0x111319;
const TITLE_BG: u32 = 0x0A0B0E;
const CARD: u32 = 0x181B22;
const BORDER: u32 = 0x262A33;
const TEXT: u32 = 0xF3F4F7;
const MUTED: u32 = 0x8B93A2;
const DIM: u32 = 0x5D6472;
const ACCENT: u32 = 0xEB3A51;
const ACCENT_TOP: u32 = 0xFF5468;
const ACCENT_BOTTOM: u32 = 0xD42640;
const GOLD: u32 = 0xF6C64A;
const AVATARS: [u32; 6] = [0xE0566B, 0x4F8EF7, 0x2FB57C, 0xF0A33C, 0x9B6CF0, 0x22B3C6];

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
    ConfirmDelete(usize, String),
    Backup(usize, String, PathBuf),
    Restore,
    Close,
}

struct Fonts {
    hero: HFONT,
    h1: HFONT,
    title: HFONT,
    body: HFONT,
    small: HFONT,
    button: HFONT,
    play: HFONT,
    tab: HFONT,
    code: HFONT,
    avatar: HFONT,
    edit: HFONT,
}

impl Fonts {
    fn new() -> Fonts {
        let n = gdi::load_embedded_fonts();
        logf!("embedded fonts loaded: {n}/4");
        let ok = n > 0;
        Fonts {
            hero: gdi::font(34, 800, ok),
            h1: gdi::font(26, 800, ok),
            title: gdi::font(17, 700, ok),
            body: gdi::font(15, 400, ok),
            small: gdi::font(13, 400, ok),
            button: gdi::font(15, 700, ok),
            play: gdi::font(30, 800, ok),
            tab: gdi::font(16, 500, ok),
            code: gdi::make_font("Consolas", 22, 700),
            avatar: gdi::font(18, 700, ok),
            edit: gdi::font(17, 400, ok),
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [
            self.hero,
            self.h1,
            self.title,
            self.body,
            self.small,
            self.button,
            self.play,
            self.tab,
            self.code,
            self.avatar,
            self.edit,
        ] {
            gdi::delete_font(f);
        }
    }
}

/// Art loaded once from the game folder (never modified).
struct Art {
    /// Main area background: splash art + gradients (home tab).
    hero: Image,
    /// Plain dark main area (account / settings tabs) with a faint art strip.
    plain: Image,
    logo: Option<Image>,
    brand: Option<Image>,
}

struct Ui {
    hwnd: HWND,
    edit: HWND,
    edit_brush: HBRUSH,
    ctx: Context,
    phase: Phase,
    tab: Tab,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    tracking_mouse: bool,
    status: String,
    flash: Option<String>,
    art: Art,
    frame: Image,
    canvas: Option<Canvas>,
    fonts: Fonts,
    /// Account of the selected profile (local files).
    account: Account,
    /// Sidebar subtitles, one per profile.
    subtitles: Vec<String>,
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

pub fn run(mut ctx: Context) -> i32 {
    if let Err(e) = ctx.settings.ensure_one(&strings::profile_title(1)) {
        logf!("creating the first profile: {e}");
    }
    let art = build_art(&ctx.install.data_dir);
    let fonts = Fonts::new();
    let Some(hwnd) = create_window() else {
        alert::error(
            std::ptr::null_mut(),
            &strings::internal_error("CreateWindowExW failed"),
        );
        return 1;
    };
    let edit = create_edit(hwnd, fonts.edit);
    // SAFETY: plain GDI brush, deleted when the window goes.
    let edit_brush = unsafe { CreateSolidBrush(gdi::colorref(CARD)) };
    let tab = match std::env::args()
        .skip_while(|a| a != "--tab")
        .nth(1)
        .as_deref()
    {
        Some("account") => Tab::Account,
        Some("settings") => Tab::Settings,
        _ => Tab::Home,
    };
    UI.with(|cell| {
        *cell.borrow_mut() = Some(Ui {
            hwnd,
            edit,
            edit_brush,
            ctx,
            phase: Phase::Idle,
            tab,
            hover: None,
            pressed: None,
            tracking_mouse: false,
            status: strings::STATUS_READY.to_string(),
            flash: None,
            frame: Image::new(WIDTH, HEIGHT, 0xFF00_0000 | BG),
            art,
            canvas: None,
            fonts,
            account: Account::default(),
            subtitles: Vec::new(),
            software_gl: false,
            last_server: None,
        })
    });
    with_ui(|ui| {
        ui.refresh_accounts();
        ui.sync_edit();
    });
    // SAFETY: hwnd is our freshly created window.
    unsafe {
        let pref = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const u32 as *const _,
            4,
        );
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
    }
    logf!("launcher window shown");
    message_loop(hwnd, edit);
    UI.with(|cell| {
        if let Some(ui) = cell.borrow_mut().take() {
            // SAFETY: our brush, no longer used.
            unsafe { DeleteObject(ui.edit_brush as HGDIOBJ) };
        }
    });
    0
}

/// Brings an already running launcher to the front. False when it has no
/// visible window (a game session is running).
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

fn ctrl_down() -> bool {
    // SAFETY: plain query.
    unsafe { GetKeyState(VK_CONTROL as i32) < 0 }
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
            let ctrl_n = key == u16::from(b'N') && ctrl_down();
            let ours = key == VK_RETURN
                || key == VK_ESCAPE
                || ctrl_n
                || (key == VK_TAB && ctrl_down())
                || (!in_edit && (key == VK_UP || key == VK_DOWN));
            if ours {
                let code = if key == VK_RETURN && in_edit {
                    0xFFFF
                } else {
                    key
                };
                unsafe { PostMessageW(hwnd, WM_KEY_ACTION, code as WPARAM, 0) };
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
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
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
        let style = WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN;
        let area = sys::work_area();
        let x = area.x + (area.w - WIDTH).max(0) / 2;
        let y = area.y + (area.h - HEIGHT).max(0) / 2;
        let title = wide(strings::APP);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            style,
            x,
            y,
            WIDTH,
            HEIGHT,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        (!hwnd.is_null()).then_some(hwnd)
    }
}

fn create_edit(parent: HWND, font: HFONT) -> HWND {
    let r = layout::NAME_BOX.inset(10);
    let class = wide("EDIT");
    // SAFETY: child control creation; strings live across the call.
    unsafe {
        let edit = CreateWindowExW(
            WS_EX_RTLREADING,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_TABSTOP | ES_RIGHT | ES_AUTOHSCROLL,
            r.x,
            r.y + 1,
            r.w,
            r.h - 2,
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

// ------------------------------------------------------------------ art

fn mirror(img: &Image) -> Image {
    let mut out = img.clone();
    for y in 0..img.h {
        let row = &mut out.px[(y * img.w) as usize..((y + 1) * img.w) as usize];
        row.reverse();
    }
    out
}

fn build_art(data: &Path) -> Art {
    let splash = data.join("Assets-SD").join("Splash");
    let hr = layout::HERO;
    let mut hero = Image::new(hr.w, hr.h, 0xFF00_0000 | BG);
    let picked = ["FC-SplashBackground@2x.png", "FC-SplashBackground.png"]
        .iter()
        .map(|f| splash.join(f))
        .find(|p| p.is_file());
    let mut source = None;
    match picked.map(|p| art::load_png(&p)) {
        Some(Ok(img)) => {
            // the heroes stand on the left after mirroring; the text column
            // on the right sits on the darker side
            let img = mirror(&img);
            hero = art::cover(&img, hr.w, hr.h);
            art::darken(&mut hero, 18);
            source = Some(img);
        }
        Some(Err(e)) => logf!("splash art: {e}"),
        None => logf!("splash art not found in {}", splash.display()),
    }
    let full = Rect::new(0, 0, hr.w, hr.h);
    art::gradient_h(&mut hero, full, (BG, 10), (BG, 215));
    art::gradient_v(
        &mut hero,
        Rect::new(0, hr.h / 3, hr.w, hr.h - hr.h / 3),
        (BG, 0),
        (BG, 250),
    );
    art::gradient_v(&mut hero, Rect::new(0, 0, hr.w, 60), (BG, 160), (BG, 0));

    let mut plain = Image::new(hr.w, hr.h, 0xFF00_0000 | BG);
    if let Some(img) = &source {
        let strip = art::cover(img, hr.w, hr.h);
        art::draw_over(&mut plain, &strip, 0, 0);
        art::darken(&mut plain, 70);
    }
    art::fill_rect(&mut plain, full, BG, 150);
    art::gradient_v(&mut plain, full, (BG, 60), (BG, 255));

    let logo_file = [
        "Fruit-Craft-F@2x.png",
        "Fruit-Craft-F.png",
        "Fruit-Craft-E@2x.png",
    ]
    .iter()
    .map(|f| splash.join(f))
    .find(|p| p.is_file());
    let logo = match logo_file.map(|p| art::load_png(&p)) {
        Some(Ok(img)) => Some(art::fit_into(&img, layout::LOGO.w, layout::LOGO.h)),
        Some(Err(e)) => {
            logf!("logo: {e}");
            None
        }
        None => None,
    };
    let brand = ["Icon-xxxhdpi.png", "Icon-xxhdpi.png", "Icon@2x.png"]
        .iter()
        .map(|f| data.join(f))
        .find(|p| p.is_file())
        .and_then(|p| art::load_png(&p).ok())
        .map(|img| art::fit_into(&img, layout::BRAND_ICON.w, layout::BRAND_ICON.h));
    Art {
        hero,
        plain,
        logo,
        brand,
    }
}

// ------------------------------------------------------------------ painting

fn avatar_color(id: usize) -> u32 {
    AVATARS[(id.saturating_sub(1)) % AVATARS.len()]
}

fn initial(name: &str, id: usize) -> String {
    name.chars()
        .find(|c| !c.is_whitespace())
        .map(String::from)
        .unwrap_or_else(|| strings::persian_digits(id))
}

impl Ui {
    fn busy(&self) -> bool {
        self.phase != Phase::Idle
    }

    fn hot(&self, h: Hit) -> bool {
        self.hover == Some(h) || self.pressed == Some(h)
    }

    fn profile_name(&self, id: usize) -> String {
        match self.ctx.settings.profile(id) {
            Some(p) if !p.name.is_empty() => p.name.clone(),
            _ => strings::profile_title(id),
        }
    }

    fn button(&mut self, r: Rect, hit: Hit, primary: bool) {
        let hot = self.hot(hit) && !self.busy();
        let f = &mut self.frame;
        if primary {
            let (t, b) = if hot {
                (0xFF6577, ACCENT)
            } else {
                (ACCENT_TOP, ACCENT_BOTTOM)
            };
            art::fill_round_rect_v(f, r, 10, t, b, 255);
        } else {
            art::fill_round_rect(f, r, 10, if hot { 0x2B303B } else { 0x1F232B }, 255);
            art::stroke_round_rect(f, r, 10, 1, if hot { 0x4A5160 } else { BORDER }, 255);
        }
    }

    fn compose(&mut self) {
        let busy = self.busy();
        let f = &mut self.frame;
        f.px.fill(0xFF00_0000 | BG);
        // main area art
        let main_bg = if self.tab == Tab::Home {
            &self.art.hero
        } else {
            &self.art.plain
        };
        art::blit(f, main_bg, layout::HERO.x, layout::HERO.y);
        // title bar
        art::fill_rect(f, layout::TITLE_BAR, TITLE_BG, 235);
        art::fill_rect(f, Rect::new(0, layout::TITLE_H - 1, WIDTH, 1), BORDER, 255);
        for h in [Hit::Close, Hit::Minimize] {
            if self.hover == Some(h) {
                let r = if h == Hit::Close {
                    layout::CLOSE
                } else {
                    layout::MINIMIZE
                };
                let c = if h == Hit::Close { 0xC4283C } else { 0x262A33 };
                art::fill_rect(f, r, c, 255);
            }
        }
        for t in Tab::ALL {
            let r = layout::tab(t);
            if self.tab == t {
                art::fill_round_rect(
                    f,
                    Rect::new(r.x + 22, r.bottom() - 4, r.w - 44, 3),
                    1,
                    ACCENT,
                    255,
                );
            } else if self.hover == Some(Hit::Tab(t)) {
                art::fill_round_rect(
                    f,
                    Rect::new(r.x + 8, 8, r.w - 16, r.h - 16),
                    8,
                    0x1C2028,
                    255,
                );
            }
        }
        if let Some(icon) = &self.art.brand {
            art::draw_over(f, icon, layout::BRAND_ICON.x, layout::BRAND_ICON.y);
        }
        // sidebar
        art::fill_rect(f, layout::SIDEBAR, SIDEBAR_BG, 255);
        art::fill_rect(
            f,
            Rect::new(MAIN_W, layout::TITLE_H, 1, HEIGHT - layout::TITLE_H),
            BORDER,
            255,
        );
        let selected = self.ctx.settings.selected;
        for (i, p) in self
            .ctx
            .settings
            .profiles
            .iter()
            .enumerate()
            .take(MAX_PROFILES)
        {
            let row = layout::profile_row(i);
            let on = p.id == selected;
            let hov = self.hover == Some(Hit::Profile(i)) && !busy;
            if on {
                art::fill_round_rect(f, row, 10, 0x1E222B, 255);
                art::fill_round_rect(
                    f,
                    Rect::new(row.right() - 4, row.y + 12, 4, row.h - 24),
                    2,
                    ACCENT,
                    255,
                );
            } else if hov {
                art::fill_round_rect(f, row, 10, 0x181B22, 255);
            }
            let av = layout::row_avatar(row);
            art::fill_round_rect(
                f,
                av,
                av.w / 2,
                avatar_color(p.id),
                if on { 255 } else { 200 },
            );
        }
        if self.ctx.settings.can_create() {
            let r = layout::NEW_PROFILE;
            let hov = (self.hover == Some(Hit::NewProfile)
                || self.pressed == Some(Hit::NewProfile))
                && !busy;
            art::fill_round_rect(f, r, 10, if hov { 0x22262F } else { 0x171A20 }, 255);
            art::stroke_round_rect(f, r, 10, 1, if hov { 0x4A5160 } else { BORDER }, 255);
        }
        // tab content
        match self.tab {
            Tab::Home => self.compose_home(),
            Tab::Account => self.compose_account(),
            Tab::Settings => self.compose_settings(),
        }
        // bottom bar
        let f = &mut self.frame;
        art::fill_rect(f, layout::BOTTOM, BG, 255);
        art::fill_rect(f, Rect::new(0, layout::BOTTOM_Y, MAIN_W, 1), BORDER, 255);
        let play = layout::PLAY;
        if busy {
            art::fill_round_rect(f, play, 12, 0x2A2E37, 255);
        } else {
            art::shadow(f, play, 12, 90);
            let hot = self.hover == Some(Hit::Play) || self.pressed == Some(Hit::Play);
            let (t, b) = if hot {
                (0xFF6A7C, 0xE23048)
            } else {
                (ACCENT_TOP, ACCENT_BOTTOM)
            };
            art::fill_round_rect_v(f, play, 12, t, b, 255);
            art::fill_round_rect(
                f,
                Rect::new(play.x + 2, play.y + 2, play.w - 4, play.h / 2 - 2),
                11,
                0xFFFFFF,
                22,
            );
        }
        let av = layout::SUMMARY_AVATAR;
        art::fill_round_rect(f, av, av.w / 2, avatar_color(selected), 255);
        art::stroke_round_rect(f, av, av.w / 2, 2, 0xFFFFFF, 60);
    }

    fn compose_home(&mut self) {
        if let Some(logo) = &self.art.logo {
            let l = layout::LOGO;
            art::draw_over(
                &mut self.frame,
                logo,
                l.right() - logo.w,
                l.y + (l.h - logo.h) / 2,
            );
        }
        for i in 0..strings::NEWS.len() {
            let r = layout::news_card(i);
            art::fill_round_rect(&mut self.frame, r, 14, 0x12151B, 215);
            art::stroke_round_rect(&mut self.frame, r, 14, 1, 0xFFFFFF, 26);
            let dot = Rect::new(r.right() - 22 - 8, r.y + 25, 8, 8);
            art::fill_round_rect(
                &mut self.frame,
                dot,
                4,
                if i == 1 { 0x4F8EF7 } else { ACCENT },
                255,
            );
        }
    }

    fn compose_account(&mut self) {
        let f = &mut self.frame;
        let nb = layout::NAME_BOX;
        art::fill_round_rect(f, nb, 10, CARD, 255);
        art::stroke_round_rect(f, nb, 10, 1, 0x3A404C, 255);
        for (card, gold) in [
            (layout::CARD_CODE, true),
            (layout::CARD_DEVICE, false),
            (layout::CARD_FOLDER, false),
        ] {
            art::fill_round_rect(f, card, 14, CARD, 235);
            art::stroke_round_rect(f, card, 14, 1, if gold { 0x5A4A22 } else { BORDER }, 255);
        }
        self.button(layout::SAVE_NAME, Hit::SaveName, false);
        let can_copy_code = self.account.restore_key.is_some();
        let can_copy_dev = self.account.device.is_some();
        let has_folder = self.account.folder.as_ref().is_some_and(|p| p.is_dir());
        if can_copy_code {
            self.button(layout::card_button(layout::CARD_CODE), Hit::CopyCode, false);
        }
        if can_copy_dev {
            self.button(
                layout::card_button(layout::CARD_DEVICE),
                Hit::CopyDevice,
                false,
            );
        }
        if has_folder {
            self.button(
                layout::card_button(layout::CARD_FOLDER),
                Hit::OpenFolder,
                false,
            );
        }
        self.button(layout::BACKUP, Hit::Backup, true);
        self.button(layout::RESTORE, Hit::Restore, false);
        let d = layout::DELETE;
        let hot = self.hot(Hit::Delete) && !self.busy();
        art::fill_round_rect(
            &mut self.frame,
            d,
            10,
            if hot { 0x3A1A21 } else { 0x1B1416 },
            255,
        );
        art::stroke_round_rect(&mut self.frame, d, 10, 1, 0x7A2A36, 255);
    }

    fn compose_settings(&mut self) {
        let s = &self.ctx.settings;
        let sel = [
            layout::SERVERS
                .iter()
                .position(|x| *x == s.server)
                .unwrap_or(1),
            layout::GRAPHICS
                .iter()
                .position(|x| *x == s.graphics)
                .unwrap_or(0),
            layout::WINDOWS
                .iter()
                .position(|x| *x == s.window)
                .unwrap_or(0),
            WINDOW_SCALES
                .iter()
                .position(|x| *x == s.window_scale)
                .unwrap_or(1),
        ];
        let counts = [3, 2, 2, WINDOW_SCALES.len()];
        let hits: [Vec<Hit>; 4] = [
            layout::SERVERS.iter().map(|x| Hit::Server(*x)).collect(),
            layout::GRAPHICS.iter().map(|x| Hit::Graphics(*x)).collect(),
            layout::WINDOWS.iter().map(|x| Hit::Window(*x)).collect(),
            WINDOW_SCALES.iter().map(|x| Hit::Scale(*x)).collect(),
        ];
        let dim_scale = s.window == WindowMode::Fullscreen;
        let busy = self.busy();
        let hover = self.hover;
        for row_i in 0..4 {
            let row = layout::setting_row(row_i);
            let f = &mut self.frame;
            art::fill_round_rect(f, row, 14, CARD, 225);
            art::stroke_round_rect(f, row, 14, 1, BORDER, 255);
            let n = counts[row_i];
            let all = Rect::new(
                layout::segment(row, n - 1, n).x,
                layout::segment(row, 0, n).y,
                layout::segment(row, 0, n).right() - layout::segment(row, n - 1, n).x,
                42,
            );
            art::fill_round_rect(f, all, 10, 0x0F1115, 255);
            for (i, hit) in hits[row_i].iter().enumerate() {
                let seg = layout::segment(row, i, n).inset(3);
                let on = sel[row_i] == i;
                let hov = hover == Some(*hit) && !busy;
                if on {
                    let alpha = if row_i == 3 && dim_scale { 120 } else { 255 };
                    art::fill_round_rect_v(f, seg, 8, ACCENT_TOP, ACCENT_BOTTOM, alpha);
                } else if hov {
                    art::fill_round_rect(f, seg, 8, 0x262A33, 255);
                }
            }
        }
        self.button(layout::OPEN_LOGS, Hit::OpenLogs, false);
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
                self.canvas = Canvas::new(hdc, WIDTH, HEIGHT);
            }
            self.compose();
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
        let f = &self.fonts;
        let s = &self.ctx.settings;
        // title bar
        gdi::text(
            dc,
            f.title,
            "×",
            layout::CLOSE,
            if self.hover == Some(Hit::Close) {
                TEXT
            } else {
                MUTED
            },
            DT_CENTER,
        );
        gdi::text(dc, f.title, "—", layout::MINIMIZE, MUTED, DT_CENTER);
        let b = layout::BRAND;
        gdi::text(
            dc,
            f.title,
            strings::BRAND,
            Rect::new(b.x + 20, 0, b.w - 20 - 28 - 30, layout::TITLE_H),
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            strings::BRAND_SUB,
            Rect::new(b.x + 20, 0, 60, layout::TITLE_H),
            ACCENT,
            DT_LEFT,
        );
        for (t, label) in [
            (Tab::Home, strings::TAB_HOME),
            (Tab::Account, strings::TAB_ACCOUNT),
            (Tab::Settings, strings::TAB_SETTINGS),
        ] {
            let c = if self.tab == t { TEXT } else { MUTED };
            gdi::text(dc, f.tab, label, layout::tab(t), c, DT_CENTER);
        }
        // sidebar
        gdi::text(
            dc,
            f.title,
            strings::PROFILES,
            layout::SIDEBAR_HEADER,
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            &strings::profile_count(s.profiles.len(), MAX_PROFILES),
            layout::SIDEBAR_HEADER,
            DIM,
            DT_LEFT,
        );
        for (i, p) in s.profiles.iter().enumerate().take(MAX_PROFILES) {
            let row = layout::profile_row(i);
            let on = p.id == s.selected;
            let name = self.profile_name(p.id);
            gdi::text(
                dc,
                f.avatar,
                &initial(&name, p.id),
                layout::row_avatar(row),
                0xFFFFFF,
                DT_CENTER,
            );
            gdi::text(
                dc,
                f.title,
                &name,
                layout::row_name(row),
                if on { TEXT } else { 0xC9CED8 },
                DT_RIGHT,
            );
            let sub = self.subtitles.get(i).map(String::as_str).unwrap_or("");
            gdi::text(
                dc,
                f.small,
                sub,
                layout::row_sub(row),
                if on { MUTED } else { DIM },
                DT_RIGHT,
            );
        }
        if s.can_create() {
            gdi::text(
                dc,
                f.button,
                strings::NEW_PROFILE,
                layout::NEW_PROFILE,
                0xC9CED8,
                DT_CENTER,
            );
        }
        match self.tab {
            Tab::Home => self.draw_home(dc),
            Tab::Account => self.draw_account(dc),
            Tab::Settings => self.draw_settings(dc),
        }
        // bottom bar
        let play_label = match self.phase {
            Phase::Idle => strings::PLAY,
            Phase::Probing => strings::CHECKING,
            Phase::Playing => strings::PLAYING,
        };
        let pf = if self.phase == Phase::Idle {
            f.play
        } else {
            f.title
        };
        let dy = if self.pressed == Some(Hit::Play) {
            1
        } else {
            0
        };
        let pr = layout::PLAY;
        gdi::text(
            dc,
            pf,
            play_label,
            Rect::new(pr.x, pr.y + dy - 2, pr.w, pr.h),
            0xFFFFFF,
            DT_CENTER,
        );
        let name = self.profile_name(s.selected);
        gdi::text(
            dc,
            f.avatar,
            &initial(&name, s.selected),
            layout::SUMMARY_AVATAR,
            0xFFFFFF,
            DT_CENTER,
        );
        gdi::text(dc, f.h1, &name, layout::SUMMARY_NAME, TEXT, DT_RIGHT);
        let server = match s.server {
            ServerChoice::Iran => strings::SERVER_IRAN,
            ServerChoice::Auto => strings::SERVER_AUTO,
            ServerChoice::Global => strings::SERVER_GLOBAL,
        };
        let graphics = match s.graphics {
            GraphicsChoice::Auto => strings::GRAPHICS_AUTO,
            GraphicsChoice::Software => strings::GRAPHICS_SAFE,
        };
        let window = match s.window {
            WindowMode::Fullscreen => strings::WINDOW_FULL,
            WindowMode::Windowed => strings::WINDOW_WINDOWED,
        };
        gdi::text(
            dc,
            f.small,
            &strings::summary(server, graphics, window),
            layout::SUMMARY_LINE,
            MUTED,
            DT_RIGHT,
        );
        let status = self.flash.as_deref().unwrap_or(&self.status);
        let color = if self.flash.is_some() { GOLD } else { DIM };
        gdi::text(dc, f.small, status, layout::STATUS, color, DT_RIGHT);
    }

    fn draw_home(&self, dc: HDC) {
        let f = &self.fonts;
        if self.art.logo.is_none() {
            gdi::text(dc, f.hero, strings::BRAND, layout::LOGO, GOLD, DT_RIGHT);
        }
        gdi::text(
            dc,
            f.hero,
            strings::HERO_TITLE,
            layout::HERO_TITLE,
            TEXT,
            DT_RIGHT,
        );
        gdi::paragraph(
            dc,
            f.body,
            strings::HERO_TEXT,
            layout::HERO_TEXT,
            0xC9CED8,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.button,
            strings::NEWS_TAG,
            layout::NEWS_TAG,
            GOLD,
            DT_RIGHT,
        );
        for (i, (title, body)) in strings::NEWS.iter().enumerate() {
            let r = layout::news_card(i);
            gdi::text(
                dc,
                f.title,
                title,
                Rect::new(r.x + 18, r.y + 14, r.w - 18 - 40, 30),
                TEXT,
                DT_RIGHT,
            );
            gdi::paragraph(
                dc,
                f.small,
                body,
                Rect::new(r.x + 18, r.y + 52, r.w - 36, r.h - 62),
                MUTED,
                DT_RIGHT,
            );
        }
    }

    fn draw_account(&self, dc: HDC) {
        let f = &self.fonts;
        let name = self.profile_name(self.ctx.settings.selected);
        gdi::text(
            dc,
            f.h1,
            &format!("{} «{}»", strings::ACCOUNT_TITLE_PREFIX, name),
            layout::ACC_TITLE,
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.body,
            strings::ACCOUNT_SUB,
            layout::ACC_SUB,
            MUTED,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.button,
            strings::NAME_LABEL,
            layout::NAME_LABEL,
            0xC9CED8,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.button,
            strings::SAVE_NAME,
            layout::SAVE_NAME,
            TEXT,
            DT_CENTER,
        );

        let pending = self
            .ctx
            .settings
            .import_dir(self.ctx.settings.selected)
            .is_dir();
        let c = layout::CARD_CODE;
        gdi::text(
            dc,
            f.title,
            strings::RESTORE_KEY,
            layout::card_label(c),
            GOLD,
            DT_RIGHT,
        );
        match &self.account.restore_key {
            Some(k) => gdi::text(dc, f.code, k, layout::card_value(c), TEXT, DT_RIGHT),
            None => gdi::text(
                dc,
                f.body,
                if pending {
                    strings::PENDING_RESTORE
                } else {
                    strings::RESTORE_KEY_NONE
                },
                layout::card_value(c),
                MUTED,
                DT_RIGHT,
            ),
        }
        if self.account.restore_key.is_some() {
            gdi::text(
                dc,
                f.button,
                strings::COPY,
                layout::card_button(c),
                TEXT,
                DT_CENTER,
            );
        }
        let d = layout::CARD_DEVICE;
        gdi::text(
            dc,
            f.title,
            strings::DEVICE_ID,
            layout::card_label(d),
            0xC9CED8,
            DT_RIGHT,
        );
        match &self.account.device {
            Some(id) => {
                gdi::text(dc, f.body, id, layout::card_value(d), TEXT, DT_RIGHT);
                gdi::text(
                    dc,
                    f.button,
                    strings::COPY,
                    layout::card_button(d),
                    TEXT,
                    DT_CENTER,
                );
            }
            None => gdi::text(
                dc,
                f.body,
                strings::DEVICE_NONE,
                layout::card_value(d),
                MUTED,
                DT_RIGHT,
            ),
        }
        let fo = layout::CARD_FOLDER;
        gdi::text(
            dc,
            f.title,
            strings::SAVE_FOLDER,
            layout::card_label(fo),
            0xC9CED8,
            DT_RIGHT,
        );
        match self.account.folder.as_ref().filter(|p| p.is_dir()) {
            Some(p) => {
                gdi::path_text(
                    dc,
                    f.small,
                    &p.display().to_string(),
                    layout::card_value(fo),
                    TEXT,
                    DT_LEFT,
                );
                gdi::text(
                    dc,
                    f.button,
                    strings::OPEN,
                    layout::card_button(fo),
                    TEXT,
                    DT_CENTER,
                );
            }
            None => gdi::text(
                dc,
                f.body,
                strings::SAVE_FOLDER_NONE,
                layout::card_value(fo),
                MUTED,
                DT_RIGHT,
            ),
        }
        gdi::text(
            dc,
            f.button,
            strings::BACKUP,
            layout::BACKUP,
            0xFFFFFF,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.button,
            strings::RESTORE,
            layout::RESTORE,
            TEXT,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.button,
            strings::DELETE,
            layout::DELETE,
            0xFF8A98,
            DT_CENTER,
        );
    }

    fn draw_settings(&self, dc: HDC) {
        let f = &self.fonts;
        let s = &self.ctx.settings;
        gdi::text(
            dc,
            f.h1,
            strings::SETTINGS_TITLE,
            layout::SET_TITLE,
            TEXT,
            DT_RIGHT,
        );
        let rows: [(&str, &str, Vec<String>, usize); 4] = [
            (
                strings::SET_SERVER,
                strings::SET_SERVER_SUB,
                vec![
                    strings::SERVER_IRAN.into(),
                    strings::SERVER_AUTO.into(),
                    strings::SERVER_GLOBAL.into(),
                ],
                layout::SERVERS
                    .iter()
                    .position(|x| *x == s.server)
                    .unwrap_or(1),
            ),
            (
                strings::SET_GRAPHICS,
                strings::SET_GRAPHICS_SUB,
                vec![strings::GRAPHICS_AUTO.into(), strings::GRAPHICS_SAFE.into()],
                layout::GRAPHICS
                    .iter()
                    .position(|x| *x == s.graphics)
                    .unwrap_or(0),
            ),
            (
                strings::SET_WINDOW,
                strings::SET_WINDOW_SUB,
                vec![strings::WINDOW_FULL.into(), strings::WINDOW_WINDOWED.into()],
                layout::WINDOWS
                    .iter()
                    .position(|x| *x == s.window)
                    .unwrap_or(0),
            ),
            (
                strings::SET_SCALE,
                strings::SET_SCALE_SUB,
                WINDOW_SCALES
                    .iter()
                    .map(|p| format!("{}٪", strings::persian_digits(*p as usize)))
                    .collect(),
                WINDOW_SCALES
                    .iter()
                    .position(|x| *x == s.window_scale)
                    .unwrap_or(1),
            ),
        ];
        for (i, (label, sub, options, on)) in rows.iter().enumerate() {
            let row = layout::setting_row(i);
            gdi::text(
                dc,
                f.title,
                label,
                layout::setting_label(row),
                TEXT,
                DT_RIGHT,
            );
            gdi::text(dc, f.small, sub, layout::setting_sub(row), MUTED, DT_RIGHT);
            for (j, o) in options.iter().enumerate() {
                let c = if j == *on { 0xFFFFFF } else { 0xAEB5C2 };
                gdi::text(
                    dc,
                    f.button,
                    o,
                    layout::segment(row, j, options.len()),
                    c,
                    DT_CENTER,
                );
            }
        }
        gdi::text(
            dc,
            f.small,
            &strings::about(env!("CARGO_PKG_VERSION")),
            layout::ABOUT,
            DIM,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.button,
            strings::OPEN_LOGS,
            layout::OPEN_LOGS,
            TEXT,
            DT_CENTER,
        );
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

    fn flash(&mut self, s: &str) {
        self.flash = Some(s.to_string());
        // SAFETY: our window; the timer clears the message.
        unsafe { SetTimer(self.hwnd, TIMER_FLASH, 3500, None) };
        self.invalidate();
    }

    fn set_busy(&mut self, phase: Phase) {
        self.phase = phase;
        // SAFETY: our edit control.
        unsafe { EnableWindow(self.edit, (phase == Phase::Idle) as i32) };
        self.invalidate();
    }

    /// Re-reads the account files of every profile.
    fn refresh_accounts(&mut self) {
        let s = &self.ctx.settings;
        self.subtitles = s
            .profiles
            .iter()
            .map(|p| {
                let acc = account::read_account(&account::read_game_info(&s.game_info_file(p.id)));
                if acc.restore_key.is_some() {
                    strings::PROFILE_SUB_READY
                } else if acc.folder.is_some() {
                    strings::PROFILE_SUB_PLAYED
                } else {
                    strings::PROFILE_SUB_NEW
                }
                .to_string()
            })
            .collect();
        self.account =
            account::read_account(&account::read_game_info(&s.game_info_file(s.selected)));
        self.invalidate();
    }

    /// Shows the name box on the account tab with the selected profile's name.
    fn sync_edit(&mut self) {
        let name = self.profile_name(self.ctx.settings.selected);
        set_text(self.edit, &name);
        let show = if self.tab == Tab::Account {
            SW_SHOW
        } else {
            SW_HIDE
        };
        // SAFETY: our edit control.
        unsafe { ShowWindow(self.edit, show) };
    }

    fn select(&mut self, id: usize) {
        if let Err(e) = self.ctx.settings.save_selected(id) {
            logf!("saving selected profile: {e}");
        }
        logf!("profile {id} selected");
        self.refresh_accounts();
        self.sync_edit();
    }

    fn set_tab(&mut self, t: Tab) {
        if self.tab != t {
            self.tab = t;
            logf!("tab {t:?}");
            self.refresh_accounts();
            self.sync_edit();
        }
    }

    fn save_name(&mut self) {
        let id = self.ctx.settings.selected;
        let typed = get_text(self.edit);
        if typed.is_empty() {
            self.sync_edit();
            return;
        }
        if let Err(e) = self.ctx.settings.rename_profile(id, &typed) {
            logf!("renaming profile {id}: {e}");
        } else {
            logf!("profile {id} renamed");
            self.flash(strings::NAME_SAVED);
        }
        self.invalidate();
    }

    fn action(&mut self, hit: Hit) -> Vec<Deferred> {
        match hit {
            Hit::Close => return vec![Deferred::Close],
            Hit::Minimize => {
                // SAFETY: our window.
                unsafe { ShowWindow(self.hwnd, SW_MINIMIZE) };
                return Vec::new();
            }
            Hit::Tab(t) => {
                self.set_tab(t);
                return Vec::new();
            }
            _ => {}
        }
        if self.busy() {
            return Vec::new();
        }
        logf!("action {:?}", hit);
        let s = &mut self.ctx.settings;
        match hit {
            Hit::Profile(i) => {
                if let Some(id) = s.profiles.get(i).map(|p| p.id) {
                    self.select(id);
                }
            }
            Hit::NewProfile => {
                let id = s.next_id();
                match s.create_profile(&strings::profile_title(id)) {
                    Ok(id) => {
                        logf!("profile {id} created");
                        self.select(id);
                        self.set_tab(Tab::Account);
                        self.sync_edit();
                        // SAFETY: our edit control.
                        unsafe {
                            SetFocus(self.edit);
                            SendMessageW(self.edit, 0x00B1 /* EM_SETSEL */, 0, -1);
                        }
                    }
                    Err(e) => {
                        logf!("creating a profile: {e}");
                        return vec![Deferred::Alert(
                            alert::Kind::Info,
                            strings::ALL_PROFILES_EXIST.into(),
                        )];
                    }
                }
            }
            Hit::Server(choice) => {
                if let Err(e) = s.save_server(choice) {
                    logf!("saving server choice: {e}");
                }
            }
            Hit::Graphics(choice) => {
                if let Err(e) = s.save_graphics(choice) {
                    logf!("saving graphics choice: {e}");
                }
            }
            Hit::Window(mode) => {
                let scale = s.window_scale;
                if let Err(e) = s.save_window(mode, scale) {
                    logf!("saving window mode: {e}");
                }
            }
            Hit::Scale(scale) => {
                if let Err(e) = s.save_window(WindowMode::Windowed, scale) {
                    logf!("saving window size: {e}");
                }
            }
            Hit::SaveName => self.save_name(),
            Hit::CopyCode | Hit::CopyDevice => {
                let v = if hit == Hit::CopyCode {
                    self.account.restore_key.clone()
                } else {
                    self.account.device.clone()
                };
                if let Some(v) = v {
                    if shell::copy_text(self.hwnd, &v) {
                        self.flash(strings::COPIED);
                    }
                }
            }
            Hit::OpenFolder => {
                if let Some(p) = self.account.folder.clone() {
                    shell::open(&p);
                }
            }
            Hit::OpenLogs => shell::open(&self.ctx.log_dir),
            Hit::Backup => {
                let id = s.selected;
                let name = self.profile_name(id);
                return match self.account.folder.clone().filter(|p| p.is_dir()) {
                    Some(folder) => vec![Deferred::Backup(id, name, folder)],
                    None => vec![Deferred::Alert(
                        alert::Kind::Info,
                        strings::BACKUP_NOTHING.into(),
                    )],
                };
            }
            Hit::Restore => {
                if !s.can_create() {
                    return vec![Deferred::Alert(
                        alert::Kind::Info,
                        strings::ALL_PROFILES_EXIST.into(),
                    )];
                }
                return vec![Deferred::Restore];
            }
            Hit::Delete => {
                if s.profiles.len() <= 1 {
                    return vec![Deferred::Alert(
                        alert::Kind::Info,
                        strings::LAST_PROFILE.into(),
                    )];
                }
                let id = s.selected;
                return vec![Deferred::ConfirmDelete(id, self.profile_name(id))];
            }
            Hit::Play => return self.start(),
            Hit::Close | Hit::Minimize | Hit::Tab(_) => {}
        }
        self.invalidate();
        Vec::new()
    }

    fn start(&mut self) -> Vec<Deferred> {
        if self.tab == Tab::Account {
            let typed = get_text(self.edit);
            if !typed.is_empty() && typed != self.profile_name(self.ctx.settings.selected) {
                self.save_name();
            }
        }
        let n = self.ctx.settings.selected;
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
        let id = self.ctx.settings.selected;
        let info_file = self.ctx.settings.game_info_file(id);
        let import_dir = self.ctx.settings.import_dir(id);
        let _ = std::fs::create_dir_all(self.ctx.settings.profile_dir(id));
        let spec = LaunchSpec {
            install: &self.ctx.install,
            profile: id,
            server,
            log_dir: &self.ctx.log_dir,
            software_gl: self.software_gl,
            window: self.ctx.settings.window,
            info_file: &info_file,
            import_dir: &import_dir,
        };
        self.last_server = Some(server);
        let child = match engine::spawn(&spec) {
            Ok(c) => c,
            Err(e) => {
                logf!("engine start failed: {e}");
                self.set_busy(Phase::Idle);
                self.set_status(strings::STATUS_READY);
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
        let mode = self.ctx.settings.window;
        let scale = self.ctx.settings.window_scale;
        std::thread::spawn(move || {
            let outcome = engine::supervise(child, mode, scale, || {
                alert::warning(std::ptr::null_mut(), &strings::game_hung(&log_dir))
            });
            post_box(hwnd as HWND, WM_GAME_ENDED, Box::new(outcome));
        });
        Vec::new()
    }

    fn on_game_ended(&mut self, o: Outcome) -> Vec<Deferred> {
        self.set_busy(Phase::Idle);
        self.set_status(strings::STATUS_ENDED);
        if o.window != self.ctx.settings.window {
            let scale = self.ctx.settings.window_scale;
            if let Err(e) = self.ctx.settings.save_window(o.window, scale) {
                logf!("saving window mode: {e}");
            }
        }
        self.refresh_accounts();
        // SAFETY: our window.
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
            SetForegroundWindow(self.hwnd);
        }
        logf!(
            "session ended (code {:?}, {} s, window seen: {}) - back to the launcher",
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
            0xFFFF => {
                self.save_name();
                // SAFETY: our window.
                unsafe { SetFocus(self.hwnd) };
                Vec::new()
            }
            0xFFFE => self.action(Hit::NewProfile),
            k if k == VK_RETURN => self.action(Hit::Play),
            k if k == VK_ESCAPE => {
                // SAFETY: our window.
                unsafe { SetFocus(self.hwnd) };
                self.sync_edit();
                Vec::new()
            }
            k if k == VK_TAB => {
                self.set_tab(self.tab.next());
                Vec::new()
            }
            k if (k == VK_UP || k == VK_DOWN) && self.phase == Phase::Idle => {
                let s = &self.ctx.settings;
                let n = s.profiles.len();
                if let Some(i) = s.index_of(s.selected) {
                    let next = if k == VK_UP {
                        (i + n - 1) % n
                    } else {
                        (i + 1) % n
                    };
                    return self.action(Hit::Profile(next));
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn hit_at(&self, x: i32, y: i32) -> Option<Hit> {
        let s = &self.ctx.settings;
        let hit = layout::hit_test(x, y, self.tab, s.profiles.len(), s.can_create())?;
        // buttons that are not drawn are not clickable
        let shown = match hit {
            Hit::CopyCode => self.account.restore_key.is_some(),
            Hit::CopyDevice => self.account.device.is_some(),
            Hit::OpenFolder => self.account.folder.as_ref().is_some_and(|p| p.is_dir()),
            _ => true,
        };
        shown.then_some(hit)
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
        let hit = self.hit_at(x, y);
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

fn backup_file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let stamp = crate::log::timestamp_utc(std::time::SystemTime::now())
        .chars()
        .take(10)
        .collect::<String>();
    format!("fruitcraft-{safe}-{stamp}.fcbackup")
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
                        ui.set_status(strings::STATUS_READY);
                        Vec::new()
                    }
                })
                .unwrap_or_default();
                run_deferred(hwnd, more);
            }
            Deferred::ConfirmDelete(id, name) => {
                if alert::confirm(
                    hwnd,
                    &strings::confirm_delete(&name),
                    strings::BTN_DELETE,
                    strings::BTN_CANCEL,
                ) {
                    let more = with_ui(|ui| match ui.ctx.settings.delete_profile(id) {
                        Ok(()) => {
                            logf!("profile {id} removed from the launcher (game data kept)");
                            let sel = ui.ctx.settings.selected;
                            ui.select(sel);
                            Vec::new()
                        }
                        Err(e) => vec![Deferred::Alert(
                            alert::Kind::Error,
                            strings::internal_error(&e.to_string()),
                        )],
                    })
                    .unwrap_or_default();
                    run_deferred(hwnd, more);
                }
            }
            Deferred::Backup(id, name, folder) => {
                let Some(path) = shell::save_file_dialog(hwnd, &backup_file_name(&name)) else {
                    continue;
                };
                let result = account::collect(&folder, &name)
                    .and_then(|b| std::fs::write(&path, account::encode(&b)));
                match result {
                    Ok(()) => {
                        logf!("profile {id} backed up to {}", path.display());
                        alert::info(hwnd, &strings::backup_saved(&path.display().to_string()));
                    }
                    Err(e) => {
                        logf!("backup of profile {id} failed: {e}");
                        alert::error(hwnd, &strings::backup_failed(&e.to_string()));
                    }
                }
            }
            Deferred::Restore => {
                let Some(path) = shell::open_file_dialog(hwnd) else {
                    continue;
                };
                let backup = std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|t| account::decode(&t));
                let backup = match backup {
                    Ok(b) => b,
                    Err(e) => {
                        logf!("restore from {}: {e}", path.display());
                        alert::error(hwnd, &strings::restore_failed(&e));
                        continue;
                    }
                };
                let name = if backup.name.trim().is_empty() {
                    strings::RESTORE.to_string()
                } else {
                    backup.name.clone()
                };
                let key = account::backup_restore_key(&backup);
                if !alert::confirm(
                    hwnd,
                    &strings::confirm_restore(&name, key.as_deref()),
                    strings::BTN_RESTORE,
                    strings::BTN_CANCEL,
                ) {
                    continue;
                }
                let more = with_ui(|ui| {
                    let s = &mut ui.ctx.settings;
                    let r = s.create_profile(&name).and_then(|id| {
                        account::stage_import(&s.import_dir(id), &backup)?;
                        Ok(id)
                    });
                    match r {
                        Ok(id) => {
                            logf!("backup {} staged for new profile {id}", path.display());
                            ui.select(id);
                            ui.set_tab(Tab::Account);
                            ui.sync_edit();
                            Vec::new()
                        }
                        Err(e) => vec![Deferred::Alert(
                            alert::Kind::Error,
                            strings::restore_failed(&e.to_string()),
                        )],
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
        WM_NCHITTEST => {
            let (sx, sy) = xy(lparam);
            let mut pt = windows_sys::Win32::Foundation::POINT { x: sx, y: sy };
            // SAFETY: valid point for our window.
            unsafe { ScreenToClient(hwnd, &mut pt) };
            with_ui(|ui| {
                if layout::is_caption(pt.x, pt.y) && ui.hit_at(pt.x, pt.y).is_none() {
                    HTCAPTION as LRESULT
                } else {
                    HTCLIENT as LRESULT
                }
            })
        }
        WM_CTLCOLOREDIT => with_ui(|ui| {
            let dc = wparam as HDC;
            // SAFETY: the edit control's DC for this paint.
            unsafe {
                SetTextColor(dc, gdi::colorref(TEXT));
                SetBkColor(dc, gdi::colorref(CARD));
            }
            ui.edit_brush as LRESULT
        }),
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
        WM_SETCURSOR => with_ui(|ui| ui.hover.is_some()).and_then(|hand| {
            hand.then(|| {
                // SAFETY: system cursor.
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                1
            })
        }),
        WM_LBUTTONDOWN => with_ui(|ui| {
            let (x, y) = xy(lparam);
            ui.pressed = ui.hit_at(x, y);
            // SAFETY: our window.
            unsafe { SetCapture(hwnd) };
            ui.invalidate();
            0
        }),
        WM_LBUTTONUP => with_ui(|ui| {
            let (x, y) = xy(lparam);
            let hit = ui.hit_at(x, y);
            let pressed = ui.pressed.take();
            // SAFETY: releasing our own capture.
            unsafe { ReleaseCapture() };
            ui.invalidate();
            if let Some(h) = hit.filter(|h| Some(*h) == pressed) {
                deferred = ui.action(h);
            }
            0
        }),
        WM_TIMER if wparam == TIMER_FLASH => with_ui(|ui| {
            // SAFETY: our timer.
            unsafe { KillTimer(hwnd, TIMER_FLASH) };
            ui.flash = None;
            ui.invalidate();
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
