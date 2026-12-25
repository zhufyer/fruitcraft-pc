//! The launcher window: a borderless dark client in the ZHUFYER PLAY brand
//! style (dark #0A0C19 base, green #16C45F accent, bold condensed upper-case
//! display words, angled "tag" shapes), laid out right-to-left (see
//! `layout.rs`).
//!
//! Start-up is one continuous transition in this same window: the ZHUFYER
//! PLAY title fades in centred and holds, then slides up and shrinks into its
//! place in the header while the launcher fades in beneath it (a click or a
//! key skips it).
//!
//! The window is drawn at a logical 1000 x 640 and scaled to fit the screen
//! (1024 x 768 shows all of it); text is rasterised at the final size.
//!
//! Threading model: all UI state lives in a thread-local `RefCell` owned by
//! the UI thread. Slow work (the server probe, watching the game) runs on
//! worker threads that hand their result back with `PostMessageW` and a boxed
//! payload. Modal things (message boxes, file dialogs) and window destruction
//! run only after the state borrow is released ("deferred" actions), so the
//! window procedure is never re-entered while the state is borrowed.
use super::alert;
use super::console;
use super::engine::{self, LaunchSpec, Outcome};
use super::gdi::{self, Canvas, DT_CENTER, DT_LEFT, DT_RIGHT};
use super::glprobe;
use super::http;
use super::probe;
use super::shell;
use super::sys;
use super::wide::wide;
use super::workbench;
use crate::account::{self, Account};
use crate::art::{self, Image};
use crate::debugcfg::{self, DebugConfig};
use crate::graphics::{self, GraphicsChoice};
use crate::layout::{
    self, AccSub, Hit, MenuItem, Rect, SetSub, Tab, View, HEIGHT, MAIN_W, SKEW, WIDTH,
};
use crate::paths::Install;
use crate::server::{self, Resolution, Server, ServerChoice};
use crate::settings::{self, Settings, WindowMode, RESOLUTIONS};
use crate::snapshot::{self, Snapshot};
use crate::update::{self, Manifest};
use crate::{logf, strings};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateSolidBrush, DeleteObject, EndPaint, ExcludeClipRect, GetDC,
    GetDeviceCaps, IntersectClipRect, InvalidateRect, ReleaseDC, RestoreDC, SaveDC, ScreenToClient,
    SetBkColor, SetTextColor, UpdateWindow, HBRUSH, HDC, HFONT, HGDIOBJ, LOGPIXELSY, PAINTSTRUCT,
    SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent,
    TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW,
    GetWindowTextW, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, MoveWindow, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowTextW, ShowWindow, TranslateMessage, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW, HTCAPTION,
    HTCLIENT, IDC_ARROW, IDC_HAND, MSG, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WM_ACTIVATE,
    WM_APP, WM_CHAR, WM_CLOSE, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WM_SETFONT, WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN,
    WS_EX_APPWINDOW, WS_EX_RTLREADING, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
};

const CLASS_NAME: &str = "FruitcraftPcLauncher";
const WM_PROBE_DONE: u32 = WM_APP + 1;
const WM_GAME_ENDED: u32 = WM_APP + 2;
const WM_KEY_ACTION: u32 = WM_APP + 3;
const WM_UPDATE_CHECKED: u32 = WM_APP + 4;
const WM_UPDATE_PROGRESS: u32 = WM_APP + 5;
const WM_UPDATE_DONE: u32 = WM_APP + 6;
const WM_MOUSELEAVE: u32 = 0x02A3;
const EM_LIMITTEXT: u32 = 0x00C5;
const ES_RIGHT: u32 = 0x0002;
const ES_AUTOHSCROLL: u32 = 0x0080;
const TIMER_FLASH: usize = 1;
const TIMER_ANIM: usize = 2;
const DWMWCP_ROUND: u32 = 2;
/// Server probe timeout (each server).
const PROBE_TIMEOUT_MS: i32 = 5000;
/// A game that exits with an error this soon is reported as a crash.
const EARLY_EXIT_SECS: u64 = 30;
/// Key codes the message loop forwards (besides real virtual keys).
const KEY_EDIT_ENTER: u16 = 0xFFFF;
const KEY_NEW_PROFILE: u16 = 0xFFFE;
/// Enter in the custom window size box.
const KEY_SIZE_ENTER: u16 = 0xFFFD;
const ES_CENTER: u32 = 0x0001;

// brand palette (ZHUFYER PLAY: #0A0C19 + #16C45F; ZHUFYER DEV: #0B192C + #38BDF8)
const BG: u32 = 0x0A0C19;
const SIDEBAR_BG: u32 = 0x0D1020;
const TITLE_BG: u32 = 0x07090F;
const CARD: u32 = 0x121629;
const CARD_HOT: u32 = 0x192039;
const BORDER: u32 = 0x232A45;
const TEXT: u32 = 0xF4F6FB;
const SOFT: u32 = 0xC7CCDA;
const MUTED: u32 = 0x8A93AD;
const DIM: u32 = 0x5B6380;
const GREEN: u32 = 0x16C45F;
const GREEN_TOP: u32 = 0x2FDA78;
const GREEN_BOTTOM: u32 = 0x0FA94F;
const ON_GREEN: u32 = 0x0A0C19;
const DEV_BG: u32 = 0x0B192C;
const DEV_BLUE: u32 = 0x38BDF8;
const GOLD: u32 = 0xF6C64A;
const RED: u32 = 0xE5484D;
const AVATARS: [u32; 6] = [0x16C45F, 0x38BDF8, 0xF6A23C, 0xE5484D, 0x9B6CF0, 0x22B3A6];

// intro timeline (ms)
const INTRO_FADE: u64 = 450;
const INTRO_HOLD: u64 = 1000;
const INTRO_MOVE: u64 = 900;
/// Size of the centred title at the start of the intro.
const INTRO_W: i32 = 560;

const LOGO_PLAY: &[u8] = include_bytes!("../../res/brand/zhufyer-play-title.png");
const LOGO_DEV: &[u8] = include_bytes!("../../res/brand/zhufyer-dev-title.png");
const MARK_PLAY: &[u8] = include_bytes!("../../res/brand/zhufyer-play-mark.png");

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

/// Where the auto-update is.
#[derive(Clone, Debug, PartialEq)]
enum UpdState {
    None,
    Checking,
    /// A newer version is in `upd_manifest`.
    Available,
    Downloading {
        done: u64,
        total: u64,
        mirror: usize,
    },
    /// Verified; the setup is starting.
    Installing,
    Failed(String),
}

struct UpdChecked {
    manual: bool,
    result: Result<Manifest, String>,
}

struct UpdProgress {
    done: u64,
    total: u64,
    mirror: usize,
}

/// Work done after the state borrow is released.
enum Deferred {
    Alert(alert::Kind, String),
    ConfirmLaunch(Resolution),
    Backup(usize, String, PathBuf),
    Restore,
    /// Start the verified setup silently (update) and close the launcher.
    RunSetup(PathBuf, PathBuf),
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
    /// Bold condensed Latin display face (brand words).
    brand: HFONT,
    brand_small: HFONT,
    brand_big: HFONT,
    /// The name box's font (real pixels: the edit control is not scaled).
    edit: HFONT,
    /// Console window controls.
    ui: HFONT,
    /// Latin values (versions, folders): the Persian face draws 0-9 as Persian digits.
    latin: HFONT,
    /// Device ids.
    mono: HFONT,
}

impl Fonts {
    fn new(scale: f32) -> Fonts {
        let n = gdi::load_embedded_fonts();
        logf!("embedded fonts loaded: {n}/4");
        let ok = n > 0;
        let brand = gdi::condensed_font(17, ok);
        logf!("brand display face: {}", gdi::face_of(brand));
        Fonts {
            hero: gdi::font(30, 800, ok),
            h1: gdi::font(24, 800, ok),
            title: gdi::font(16, 700, ok),
            body: gdi::font(14, 400, ok),
            small: gdi::font(12, 400, ok),
            button: gdi::font(14, 700, ok),
            play: gdi::font(28, 800, ok),
            tab: gdi::font(15, 500, ok),
            code: gdi::make_font("Consolas", 17, 700),
            avatar: gdi::font(17, 700, ok),
            brand,
            brand_small: gdi::condensed_font(14, ok),
            brand_big: gdi::condensed_font(26, ok),
            edit: gdi::font(((16.0 * scale).round() as i32).max(10), 400, ok),
            ui: gdi::font(14, 500, ok),
            latin: gdi::make_font("Segoe UI", 13, 400),
            mono: gdi::make_font("Consolas", 15, 400),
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
            self.brand,
            self.brand_small,
            self.brand_big,
            self.edit,
            self.ui,
            self.latin,
            self.mono,
        ] {
            gdi::delete_font(f);
        }
    }
}

/// Art loaded once (the game's own art is never modified).
struct Art {
    /// Main area background: splash art + gradients (home tab).
    hero: Image,
    /// Plain dark main area (other tabs) with a faint art strip.
    plain: Image,
    /// Fruitcraft logo (home).
    logo: Option<Image>,
    /// ZHUFYER PLAY title: full size (intro) and header size.
    play_title: Option<Image>,
    play_header: Option<Image>,
    /// Info page logos.
    play_info: Option<Image>,
    dev_info: Option<Image>,
    play_mark: Option<Image>,
}

/// The start-up transition.
struct Intro {
    start: Instant,
    hold: u64,
}

impl Intro {
    fn total(&self) -> u64 {
        INTRO_FADE + self.hold + INTRO_MOVE
    }
}

/// The delete dialog of a profile.
#[derive(Clone, Debug)]
struct DelDialog {
    id: usize,
    name: String,
    /// Also remove the profile's own game save.
    wipe: bool,
    has_code: bool,
    /// The only profile: a fresh one replaces it.
    last: bool,
}

/// One tile of an account page grid.
struct TileInfo {
    icon: Option<String>,
    name: String,
    sub: String,
    /// Green frame / text (active hero, unlocked achievement).
    accent: bool,
    /// Faded (locked achievement).
    dim: bool,
    /// Picture used when `icon` is missing from the game's files (the game
    /// itself names a few pictures it does not ship).
    fallback: Option<&'static str>,
}

struct Ui {
    hwnd: HWND,
    edit: HWND,
    /// Settings / display: the custom window size box.
    size_edit: HWND,
    edit_brush: HBRUSH,
    ctx: Context,
    phase: Phase,
    tab: Tab,
    acc: AccSub,
    set: SetSub,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    tracking_mouse: bool,
    status: String,
    flash: Option<String>,
    art: Art,
    frame: Image,
    canvas: Option<Canvas>,
    screen: Option<Canvas>,
    overlay: Option<Canvas>,
    fonts: Fonts,
    /// Window pixels per logical pixel.
    scale: f32,
    /// Account of the selected profile (local files).
    account: Account,
    /// What the game last saw of the selected profile's account.
    snapshot: Option<Snapshot>,
    /// Sidebar subtitles, one per profile.
    subtitles: Vec<String>,
    /// Software OpenGL decided for the current start.
    software_gl: bool,
    /// Server of the running / last session (for the automatic restart).
    last_server: Option<Server>,
    /// Sidebar and grid scroll offsets (logical pixels).
    scroll: i32,
    grid_scroll: i32,
    /// Card / hero icons from the game folder, by relative path.
    icons: HashMap<String, Option<Image>>,
    debug: DebugConfig,
    debug_path: PathBuf,
    intro: Option<Intro>,
    /// The name box of a just-created profile is being edited: Enter saves the
    /// name (not Play) and the box gets the focus back when the window is
    /// activated again.
    naming: bool,
    upd: UpdState,
    upd_manifest: Option<Manifest>,
    /// The update dialog is open.
    upd_dialog: bool,
    /// The dialog was shown once for the current manifest.
    upd_shown: bool,
    upd_cancel: Arc<AtomicBool>,
    /// Last result of a check (info tab).
    upd_note: String,
    /// The game's avatar picture of each profile (relative to data\), by list position.
    avatars: Vec<Option<String>>,
    /// Circle-cut avatar pictures by (path, diameter).
    avatar_cache: HashMap<(String, i32), Option<Image>>,
    /// Last avatar logged per profile id (logged when it changes).
    avatar_logged: HashMap<usize, Option<String>>,
    /// Sidebar label of each profile (the in-game name unless the player
    /// named the profile), by list position.
    labels: Vec<String>,
    /// Last label source logged per profile id.
    label_logged: HashMap<usize, String>,
    del: Option<DelDialog>,
    /// Profile context menu: (profile id, row y).
    menu: Option<(usize, i32)>,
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

fn screen_dpi() -> i32 {
    // SAFETY: screen DC borrowed and released.
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let d = GetDeviceCaps(dc, LOGPIXELSY as _);
        ReleaseDC(std::ptr::null_mut(), dc);
        d
    }
}

fn arg_value(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

pub fn run(mut ctx: Context) -> i32 {
    if let Err(e) = ctx.settings.ensure_one(&strings::profile_title(1)) {
        logf!("creating the first profile: {e}");
    }
    let area = sys::work_area();
    let scale = layout::fit_scale(area.w, area.h, screen_dpi());
    logf!(
        "work area {}x{}, window scale {scale} ({}x{})",
        area.w,
        area.h,
        (WIDTH as f32 * scale).round(),
        (HEIGHT as f32 * scale).round()
    );
    let art = build_art(&ctx.install.data_dir);
    let fonts = Fonts::new(scale);
    let Some(hwnd) = create_window(scale) else {
        alert::error(
            std::ptr::null_mut(),
            &strings::internal_error("CreateWindowExW failed"),
        );
        return 1;
    };
    let edit = create_edit(hwnd, fonts.edit, scale);
    let size_edit = create_size_edit(hwnd, fonts.edit, scale);
    // SAFETY: plain GDI brush, deleted when the window goes.
    let edit_brush = unsafe { CreateSolidBrush(gdi::colorref(CARD)) };
    let tab = match arg_value("--tab").as_deref() {
        Some("account") => Tab::Account,
        Some("settings") => Tab::Settings,
        Some("info") => Tab::Info,
        _ => Tab::Home,
    };
    let debug_path = ctx.install.exe_dir.join(debugcfg::FILE);
    let debug = debugcfg::load(&debug_path);
    logf!(
        "debug mode {} ({}{})",
        if debug.enabled { "on" } else { "off" },
        debug_path.display(),
        if debug_path.is_file() {
            ""
        } else {
            ", missing"
        }
    );
    let no_intro = std::env::args().any(|a| a == "--no-intro");
    let hold = std::env::var("FRUITCRAFT_INTRO_HOLD_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(INTRO_HOLD)
        .min(60_000);
    let intro = (!no_intro && art.play_title.is_some()).then(|| Intro {
        start: Instant::now(),
        hold,
    });
    UI.with(|cell| {
        *cell.borrow_mut() = Some(Ui {
            hwnd,
            edit,
            size_edit,
            edit_brush,
            ctx,
            phase: Phase::Idle,
            tab,
            acc: AccSub::Heroes,
            set: SetSub::General,
            hover: None,
            pressed: None,
            tracking_mouse: false,
            status: strings::STATUS_READY.to_string(),
            flash: None,
            frame: Image::new(WIDTH, HEIGHT, 0xFF00_0000 | BG),
            art,
            canvas: None,
            screen: None,
            overlay: None,
            fonts,
            scale,
            account: Account::default(),
            snapshot: None,
            subtitles: Vec::new(),
            software_gl: false,
            last_server: None,
            scroll: 0,
            grid_scroll: 0,
            icons: HashMap::new(),
            debug,
            debug_path,
            intro,
            naming: false,
            upd: UpdState::None,
            upd_manifest: None,
            upd_dialog: false,
            upd_shown: false,
            upd_cancel: Arc::new(AtomicBool::new(false)),
            upd_note: String::new(),
            avatars: Vec::new(),
            avatar_cache: HashMap::new(),
            avatar_logged: HashMap::new(),
            labels: Vec::new(),
            label_logged: HashMap::new(),
            del: None,
            menu: None,
        })
    });
    with_ui(|ui| {
        ui.refresh_accounts();
        ui.reveal_selected();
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
        if with_ui(|ui| ui.intro.is_some()).unwrap_or(false) {
            SetTimer(hwnd, TIMER_ANIM, 15, None);
            logf!("intro started (hold {hold} ms)");
        }
    }
    logf!("launcher window shown");
    with_ui(|ui| {
        if ui.ctx.settings.auto_update {
            ui.check_update(false);
        } else {
            logf!("update: automatic check off (settings)");
        }
    });
    message_loop(hwnd, edit, size_edit);
    console::close();
    workbench::close();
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

fn message_loop(hwnd: HWND, edit: HWND, size_edit: HWND) {
    // SAFETY: standard Win32 message loop with a zeroed MSG.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let r = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if r == 0 || r == -1 {
            break;
        }
        // only the launcher window's keys (the debug console has its own)
        if msg.message == WM_KEYDOWN
            && (msg.hwnd == hwnd || msg.hwnd == edit || msg.hwnd == size_edit)
        {
            let key = msg.wParam as u16;
            let in_edit = msg.hwnd == edit || msg.hwnd == size_edit;
            let ctrl_n = key == u16::from(b'N') && ctrl_down();
            let digit =
                !in_edit && !ctrl_down() && (u16::from(b'1')..=u16::from(b'5')).contains(&key);
            let ours = key == VK_RETURN
                || key == VK_ESCAPE
                || ctrl_n
                || digit
                || (key == VK_TAB && ctrl_down())
                || (!in_edit
                    && (key == VK_UP
                        || key == VK_DOWN
                        || key == VK_PRIOR
                        || key == VK_NEXT
                        || key == VK_DELETE));
            if ours {
                let code = if key == VK_RETURN && msg.hwnd == edit {
                    KEY_EDIT_ENTER
                } else if key == VK_RETURN && msg.hwnd == size_edit {
                    KEY_SIZE_ENTER
                } else if ctrl_n {
                    KEY_NEW_PROFILE
                } else {
                    key
                };
                unsafe { PostMessageW(hwnd, WM_KEY_ACTION, code as WPARAM, 0) };
                continue;
            }
        }
        if msg.message == WM_CHAR && msg.hwnd == hwnd {
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ------------------------------------------------------------------ window creation

fn px(v: i32, scale: f32) -> i32 {
    (v as f32 * scale).round() as i32
}

fn create_window(scale: f32) -> Option<HWND> {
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
        let (w, h) = (px(WIDTH, scale), px(HEIGHT, scale));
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

fn create_edit(parent: HWND, font: HFONT, scale: f32) -> HWND {
    let r = layout::NAME_BOX.inset(9);
    let class = wide("EDIT");
    // SAFETY: child control creation; strings live across the call.
    unsafe {
        let edit = CreateWindowExW(
            WS_EX_RTLREADING,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_TABSTOP | ES_RIGHT | ES_AUTOHSCROLL,
            px(r.x, scale),
            px(r.y + 1, scale),
            px(r.w, scale),
            px(r.h - 2, scale),
            parent,
            std::ptr::null_mut(),
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
        if !edit.is_null() {
            SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(edit, EM_LIMITTEXT, settings::MAX_NAME_CHARS as WPARAM, 0);
            MoveWindow(
                edit,
                px(r.x, scale),
                px(r.y + 1, scale),
                px(r.w, scale),
                px(r.h - 2, scale),
                0,
            );
        }
        edit
    }
}

/// The custom window size box (Settings / display), digits left-to-right.
fn create_size_edit(parent: HWND, font: HFONT, scale: f32) -> HWND {
    let r = layout::CUSTOM_BOX.inset(8);
    let class = wide("EDIT");
    // SAFETY: child control creation; strings live across the call.
    unsafe {
        let edit = CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_TABSTOP | ES_CENTER | ES_AUTOHSCROLL,
            px(r.x, scale),
            px(r.y + 1, scale),
            px(r.w, scale),
            px(r.h - 2, scale),
            parent,
            std::ptr::null_mut(),
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
        if !edit.is_null() {
            SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(edit, EM_LIMITTEXT, 16, 0);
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

fn get_raw_text(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 64];
    // SAFETY: buf is writable for its length.
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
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

fn embedded(bytes: &[u8], what: &str) -> Option<Image> {
    match art::load_png_bytes(bytes) {
        Ok(i) => Some(i),
        Err(e) => {
            logf!("{what}: {e}");
            None
        }
    }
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
            art::darken(&mut hero, 22);
            source = Some(img);
        }
        Some(Err(e)) => logf!("splash art: {e}"),
        None => logf!("splash art not found in {}", splash.display()),
    }
    let full = Rect::new(0, 0, hr.w, hr.h);
    art::gradient_h(&mut hero, full, (BG, 20), (BG, 225));
    art::gradient_v(
        &mut hero,
        Rect::new(0, hr.h / 3, hr.w, hr.h - hr.h / 3),
        (BG, 0),
        (BG, 250),
    );
    art::gradient_v(&mut hero, Rect::new(0, 0, hr.w, 60), (BG, 170), (BG, 0));

    let mut plain = Image::new(hr.w, hr.h, 0xFF00_0000 | BG);
    if let Some(img) = &source {
        let strip = art::cover(img, hr.w, hr.h);
        art::draw_over(&mut plain, &strip, 0, 0);
        art::darken(&mut plain, 75);
    }
    art::fill_rect(&mut plain, full, BG, 165);
    art::gradient_v(&mut plain, full, (BG, 70), (BG, 255));
    // a faint green glow in the top right corner (brand accent)
    art::gradient_h(
        &mut plain,
        Rect::new(hr.w - 260, 0, 260, 3),
        (GREEN, 0),
        (GREEN, 170),
    );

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
    let play = embedded(LOGO_PLAY, "ZHUFYER PLAY title");
    let dev = embedded(LOGO_DEV, "ZHUFYER DEV title");
    let info_box = layout::info_logo(layout::INFO_PUBLISHER);
    Art {
        hero,
        plain,
        logo,
        play_header: play
            .as_ref()
            .map(|i| art::fit_into(i, layout::BRAND_LOGO.w, layout::BRAND_LOGO.h)),
        play_info: play
            .as_ref()
            .map(|i| art::fit_into(i, info_box.w, info_box.h)),
        dev_info: dev
            .as_ref()
            .map(|i| art::fit_into(i, info_box.w, info_box.h)),
        play_title: play.map(|i| art::fit_into(&i, INTRO_W, INTRO_W)),
        play_mark: embedded(MARK_PLAY, "ZHUFYER PLAY mark").map(|i| art::fit_into(&i, 30, 30)),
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

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn lerp(a: i32, b: i32, t: f32) -> i32 {
    (a as f32 + (b - a) as f32 * t).round() as i32
}

/// A line `w` pixels thick from (x0, y0) to (x1, y1).
fn thick_line(
    img: &mut Image,
    (x0, y0): (f32, f32),
    (x1, y1): (f32, f32),
    w: i32,
    rgb: u32,
    alpha: u32,
) {
    let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 + (x1 - x0) * t - w as f32 / 2.0).round() as i32;
        let y = (y0 + (y1 - y0) * t - w as f32 / 2.0).round() as i32;
        art::fill_rect(img, Rect::new(x, y, w, w), rgb, alpha);
    }
}

/// A check mark inside the box `b`.
fn tick(img: &mut Image, b: Rect, rgb: u32) {
    let (x, y, w, h) = (b.x as f32, b.y as f32, b.w as f32, b.h as f32);
    thick_line(
        img,
        (x + w * 0.24, y + h * 0.52),
        (x + w * 0.43, y + h * 0.72),
        3,
        rgb,
        255,
    );
    thick_line(
        img,
        (x + w * 0.43, y + h * 0.72),
        (x + w * 0.78, y + h * 0.3),
        3,
        rgb,
        255,
    );
}

/// A small trash can centred in `r`.
fn trash_icon(img: &mut Image, r: Rect, rgb: u32, alpha: u32) {
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    art::fill_rect(img, Rect::new(cx - 3, cy - 9, 6, 2), rgb, alpha);
    art::fill_round_rect(img, Rect::new(cx - 8, cy - 7, 16, 3), 1, rgb, alpha);
    art::stroke_round_rect(img, Rect::new(cx - 6, cy - 3, 12, 12), 2, 2, rgb, alpha);
    art::fill_rect(img, Rect::new(cx - 2, cy, 1, 6), rgb, alpha);
    art::fill_rect(img, Rect::new(cx + 1, cy, 1, 6), rgb, alpha);
}

/// Draws one clipped text call: `f` runs with drawing limited to `clip`.
fn clipped(dc: HDC, clip: Rect, f: impl FnOnce()) {
    // SAFETY: SaveDC/RestoreDC bracket the clip change on our memory DC.
    unsafe {
        let saved = SaveDC(dc);
        IntersectClipRect(dc, clip.x, clip.y, clip.right(), clip.bottom());
        f();
        RestoreDC(dc, saved);
    }
}

impl Ui {
    fn busy(&self) -> bool {
        self.phase != Phase::Idle
    }

    fn hot(&self, h: Hit) -> bool {
        self.hover == Some(h) || self.pressed == Some(h)
    }

    fn view(&self) -> View {
        View {
            tab: self.tab,
            acc: self.acc,
            set: self.set,
            profiles: self.ctx.settings.profiles.len(),
            scroll: self.scroll,
            dialog: self.upd_dialog,
            del: self.del.is_some(),
            menu: self.menu.map(|m| m.1),
        }
    }

    /// What the sidebar calls profile `i` (list position).
    fn label(&self, i: usize) -> String {
        match self.labels.get(i) {
            Some(l) => l.clone(),
            None => self
                .ctx
                .settings
                .profiles
                .get(i)
                .map(|p| self.profile_name(p.id))
                .unwrap_or_default(),
        }
    }

    /// The label of profile `id`.
    fn display_name(&self, id: usize) -> String {
        match self.ctx.settings.index_of(id) {
            Some(i) => self.label(i),
            None => self.profile_name(id),
        }
    }

    /// The game's avatar picture of a profile (by id), when known.
    fn avatar_rel(&self, id: usize) -> Option<String> {
        let i = self.ctx.settings.index_of(id)?;
        self.avatars.get(i).cloned().flatten()
    }

    /// The avatar picture cut to a circle of diameter `d` (cached).
    fn avatar_img(&mut self, rel: &str, d: i32) -> Option<Image> {
        let key = (rel.to_string(), d);
        if !self.avatar_cache.contains_key(&key) {
            let base = self.ctx.install.data_dir.join(rel.replace('/', "\\"));
            let hi = base.with_file_name(format!(
                "{}@2x.png",
                base.file_stem().and_then(|s| s.to_str()).unwrap_or("")
            ));
            let img = [hi, base]
                .iter()
                .find(|p| p.is_file())
                .and_then(|p| art::load_png(p).ok())
                .map(|i| art::circle(&i, d));
            self.avatar_cache.insert(key.clone(), img);
        }
        self.avatar_cache.get(&key).cloned().flatten()
    }

    /// Was the avatar of this size drawn (so no letter goes on top)?
    fn has_avatar(&self, rel: Option<&String>, d: i32) -> bool {
        rel.is_some_and(|r| {
            self.avatar_cache
                .get(&(r.clone(), d))
                .is_some_and(|o| o.is_some())
        })
    }

    /// Is this an installed copy (setup + uninstaller) rather than the portable zip?
    fn installed(&self) -> bool {
        let d = &self.ctx.install.exe_dir;
        d.join("install-manifest.txt").is_file() && d.join("uninstall.exe").is_file()
    }

    fn update_asset(&self) -> Option<update::Asset> {
        let m = self.upd_manifest.as_ref()?;
        if self.installed() {
            m.setup.clone()
        } else {
            m.windows_zip.clone()
        }
    }

    fn profile_name(&self, id: usize) -> String {
        match self.ctx.settings.profile(id) {
            Some(p) if !p.name.is_empty() => p.name.clone(),
            _ => strings::profile_title(id),
        }
    }

    fn restore_key(&self) -> Option<String> {
        self.account
            .restore_key
            .clone()
            .or_else(|| self.snapshot.as_ref().and_then(|s| s.restore_key.clone()))
    }

    /// Tiles of the current account sub-page.
    fn tiles(&self) -> Vec<TileInfo> {
        let Some(s) = &self.snapshot else {
            return Vec::new();
        };
        let num = |v: i64| strings::persian_number(&v.to_string());
        match self.acc {
            AccSub::Heroes => s
                .heroes
                .iter()
                .map(|it| TileInfo {
                    icon: it.icon.clone(),
                    name: it
                        .name
                        .clone()
                        .unwrap_or_else(|| strings::unknown_card(it.base_id)),
                    sub: {
                        let p = it
                            .power
                            .map(|p| format!("قدرت {}", num(p)))
                            .unwrap_or_default();
                        if it.active {
                            format!("{}  ·  {p}", strings::ACTIVE_HERO)
                        } else {
                            p
                        }
                    },
                    accent: it.active,
                    dim: false,
                    fallback: None,
                })
                .collect(),
            AccSub::Cards => s
                .cards
                .iter()
                .map(|it| TileInfo {
                    icon: it.icon.clone(),
                    name: it
                        .name
                        .clone()
                        .unwrap_or_else(|| strings::unknown_card(it.base_id)),
                    sub: strings::card_line(it.count, it.power),
                    accent: false,
                    dim: false,
                    fallback: None,
                })
                .collect(),
            AccSub::Buildings => {
                let mut out: Vec<TileInfo> = s
                    .buildings
                    .iter()
                    .map(|b| {
                        let key = b.key.clone().unwrap_or_default();
                        TileInfo {
                            icon: b.icon.clone(),
                            name: b
                                .name
                                .clone()
                                .filter(|n| !n.trim().is_empty())
                                .unwrap_or_else(|| strings::building_name(&key).to_string()),
                            sub: strings::building_line(b.level, b.max_level, b.items, b.tribe),
                            accent: false,
                            dim: false,
                            fallback: None,
                        }
                    })
                    .collect();
                // league 0 = not in a league yet (the game has no icon for it)
                let league = s.league_id.filter(|n| *n > 0);
                let league_icon = league.map(|n| format!("Assets-SD/League/League ICON {n}.png"));
                let res: [(&str, Option<String>, Option<String>); 9] = [
                    (
                        "gold",
                        Some("Assets-SD/Navbar/FC-navbar-gold.png".into()),
                        s.gold.map(num),
                    ),
                    (
                        "nectar",
                        Some("Assets-SD/Navbar/FC-navbar-nectar.png".into()),
                        s.nectar.map(num),
                    ),
                    (
                        "xp",
                        Some("Assets-SD/BattleItems/FC-Outcome-XP.png".into()),
                        s.xp.map(num),
                    ),
                    (
                        "rank",
                        Some("Assets-SD/BattleItems/rank.png".into()),
                        s.rank.or(s.league_rank).map(num),
                    ),
                    (
                        "power",
                        Some("Assets-SD/Heroes/powerIcon-Small.png".into()),
                        s.power.map(num),
                    ),
                    ("league", league_icon, league.map(strings::league_value)),
                    (
                        "won",
                        Some("Assets-SD/General/FC-tick.png".into()),
                        s.won.map(num),
                    ),
                    (
                        "lost",
                        Some("Assets-SD/General/FC-death-skull.png".into()),
                        s.lost.map(num),
                    ),
                    (
                        "tribe",
                        Some("Assets-SD/Buildings/FC-tribe.png".into()),
                        s.tribe.clone().filter(|t| !t.trim().is_empty()),
                    ),
                ];
                for (key, icon, value) in res {
                    if let Some(v) = value {
                        out.push(TileInfo {
                            icon,
                            name: strings::resource_name(key).to_string(),
                            sub: v,
                            accent: false,
                            dim: false,
                            fallback: None,
                        });
                    }
                }
                out
            }
            AccSub::Achievements => s
                .achievement_list
                .iter()
                .filter(|a| !a.locked)
                .chain(s.achievement_list.iter().filter(|a| a.locked))
                .map(|a| TileInfo {
                    icon: a.icon.clone(),
                    name: a
                        .name
                        .clone()
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| strings::achievement_fallback(a.base_id)),
                    sub: if a.locked {
                        strings::ACH_LOCKED.to_string()
                    } else {
                        strings::ACH_UNLOCKED.to_string()
                    },
                    accent: !a.locked,
                    dim: a.locked,
                    fallback: (!a.locked).then_some("Assets-SD/General/FC-tick.png"),
                })
                .collect(),
            AccSub::Manage => Vec::new(),
        }
    }

    fn icon(&mut self, rel: &str) -> Option<&Image> {
        if !self.icons.contains_key(rel) {
            let base = self.ctx.install.data_dir.join(rel.replace('/', "\\"));
            let hi = base.with_file_name(format!(
                "{}@2x.png",
                base.file_stem().and_then(|s| s.to_str()).unwrap_or("")
            ));
            let img = [hi, base]
                .iter()
                .find(|p| p.is_file())
                .and_then(|p| art::load_png(p).ok())
                .map(|i| art::fit_into(&i, 44, 44));
            self.icons.insert(rel.to_string(), img);
        }
        self.icons.get(rel).and_then(|o| o.as_ref())
    }

    /// Brand button: `primary` = green angled tag, else a dark outlined one.
    fn button(&mut self, r: Rect, hit: Hit, primary: bool) {
        let hot = self.hot(hit) && !self.busy();
        let f = &mut self.frame;
        if primary {
            let (t, b) = if hot {
                (0x45E58A, GREEN)
            } else {
                (GREEN_TOP, GREEN_BOTTOM)
            };
            art::fill_parallelogram_v(f, r, SKEW, t, b, 255);
        } else {
            art::fill_parallelogram(f, r, SKEW, if hot { 0x2A3356 } else { 0x1A2038 }, 255);
            art::fill_parallelogram(
                f,
                Rect::new(r.x, r.bottom() - 2, r.w - SKEW / 5, 2),
                SKEW / 5,
                if hot { GREEN } else { BORDER },
                255,
            );
        }
    }

    fn switch(&mut self, r: Rect, on: bool, enabled: bool) {
        let f = &mut self.frame;
        let alpha = if enabled { 255 } else { 110 };
        art::fill_round_rect(f, r, r.h / 2, if on { GREEN } else { 0x2A3150 }, alpha);
        let d = r.h - 6;
        let x = if on { r.right() - 3 - d } else { r.x + 3 };
        art::fill_round_rect(f, Rect::new(x, r.y + 3, d, d), d / 2, 0xFFFFFF, alpha);
    }

    fn tag(&mut self, r: Rect, color: u32) {
        art::fill_parallelogram(&mut self.frame, r, SKEW * r.h / 26, color, 255);
    }

    fn compose(&mut self) {
        let busy = self.busy();
        let intro_running = self.intro.is_some();
        {
            let f = &mut self.frame;
            f.px.fill(0xFF00_0000 | BG);
            let main_bg = if self.tab == Tab::Home {
                &self.art.hero
            } else {
                &self.art.plain
            };
            art::blit(f, main_bg, layout::HERO.x, layout::HERO.y);
            // title bar
            art::fill_rect(f, layout::TITLE_BAR, TITLE_BG, 240);
            art::fill_rect(f, Rect::new(0, layout::TITLE_H - 1, WIDTH, 1), BORDER, 255);
            art::fill_rect(
                f,
                Rect::new(MAIN_W, layout::TITLE_H - 2, WIDTH - MAIN_W, 2),
                GREEN,
                255,
            );
            for h in [Hit::Close, Hit::Minimize] {
                if self.hover == Some(h) {
                    let r = if h == Hit::Close {
                        layout::CLOSE
                    } else {
                        layout::MINIMIZE
                    };
                    art::fill_rect(f, r, if h == Hit::Close { 0xC4283C } else { 0x1C2240 }, 255);
                }
            }
        }
        for t in Tab::ALL {
            let r = layout::tab(t);
            if self.tab == t {
                self.tag(Rect::new(r.x + 18, r.bottom() - 6, r.w - 36, 4), GREEN);
            } else if self.hover == Some(Hit::Tab(t)) {
                art::fill_parallelogram(
                    &mut self.frame,
                    Rect::new(r.x + 8, 10, r.w - 16, r.h - 20),
                    6,
                    0x161B33,
                    255,
                );
            }
        }
        if !intro_running {
            if let Some(logo) = &self.art.play_header {
                let l = layout::BRAND_LOGO;
                art::draw_over(
                    &mut self.frame,
                    logo,
                    l.right() - logo.w,
                    l.y + (l.h - logo.h) / 2,
                );
            }
        }
        self.compose_sidebar(busy);
        match self.tab {
            Tab::Home => self.compose_home(),
            Tab::Account => self.compose_account(),
            Tab::Settings => self.compose_settings(),
            Tab::Info => self.compose_info(),
        }
        // bottom bar
        {
            let f = &mut self.frame;
            art::fill_rect(f, layout::BOTTOM, BG, 255);
            art::fill_rect(f, Rect::new(0, layout::BOTTOM_Y, MAIN_W, 1), BORDER, 255);
        }
        let play = layout::PLAY;
        if busy {
            art::fill_parallelogram(&mut self.frame, play, 16, 0x222944, 255);
        } else {
            let hot = self.hover == Some(Hit::Play) || self.pressed == Some(Hit::Play);
            let f = &mut self.frame;
            art::fill_parallelogram(
                f,
                Rect::new(play.x + 4, play.y + 5, play.w, play.h),
                16,
                0x000000,
                90,
            );
            let (t, b) = if hot {
                (0x4BEA90, 0x14B859)
            } else {
                (GREEN_TOP, GREEN_BOTTOM)
            };
            art::fill_parallelogram_v(f, play, 16, t, b, 255);
            art::fill_parallelogram(
                f,
                Rect::new(play.x + 8, play.y + 3, play.w - 12, play.h / 2 - 4),
                8,
                0xFFFFFF,
                26,
            );
        }
        let selected = self.ctx.settings.selected;
        let av = layout::SUMMARY_AVATAR;
        let pic = self
            .avatar_rel(selected)
            .and_then(|r| self.avatar_img(&r, av.w));
        let f = &mut self.frame;
        match &pic {
            Some(img) => {
                art::fill_round_rect(f, av, av.w / 2, 0x1A2038, 255);
                art::draw_over(f, img, av.x, av.y);
            }
            None => art::fill_round_rect(f, av, av.w / 2, avatar_color(selected), 255),
        }
        art::stroke_round_rect(f, av, av.w / 2, 2, 0xFFFFFF, 60);
        if self.upd_dialog {
            self.compose_update();
        } else if self.del.is_some() {
            self.compose_delete();
        }
        if self.menu.is_some() {
            self.compose_menu();
        }
    }

    /// Dark veil over the main area under a dialog.
    fn veil(&mut self) {
        art::fill_rect(
            &mut self.frame,
            Rect::new(
                0,
                layout::TITLE_H,
                MAIN_W,
                layout::BOTTOM_Y - layout::TITLE_H,
            ),
            0x04050B,
            185,
        );
    }

    fn compose_delete(&mut self) {
        let Some(d) = self.del.clone() else {
            return;
        };
        self.veil();
        let r = layout::DEL_DLG;
        {
            let f = &mut self.frame;
            art::shadow(f, r, 14, 120);
            art::fill_round_rect(f, r, 14, CARD, 255);
            art::stroke_round_rect(f, r, 14, 1, BORDER, 255);
            art::fill_parallelogram(f, Rect::new(r.right() - 190, r.y, 150, 4), 4, RED, 255);
            art::fill_parallelogram(f, layout::DEL_TAG, SKEW, RED, 255);
            let w = layout::DEL_WIPE;
            let hot = self.hover == Some(Hit::DelWipe);
            art::fill_round_rect(
                f,
                w,
                10,
                if d.wipe {
                    0x2A1219
                } else if hot {
                    CARD_HOT
                } else {
                    0x0E1224
                },
                255,
            );
            art::stroke_round_rect(f, w, 10, 1, if d.wipe { RED } else { BORDER }, 255);
            let b = layout::DEL_WIPE_BOX;
            if d.wipe {
                art::fill_round_rect(f, b, 5, RED, 255);
                tick(f, b, 0xFFFFFF);
            } else {
                art::fill_round_rect(f, b, 5, 0x0A0D1C, 255);
                art::stroke_round_rect(f, b, 5, 2, if hot { SOFT } else { MUTED }, 255);
            }
        }
        let c = layout::DEL_CONFIRM;
        let hot = self.hot(Hit::DelConfirm);
        art::fill_parallelogram(
            &mut self.frame,
            c,
            SKEW,
            if hot { 0xF0646A } else { RED },
            255,
        );
        self.button(layout::DEL_BACKUP, Hit::DelBackup, false);
        self.button(layout::DEL_CANCEL, Hit::DelCancel, false);
    }

    fn compose_menu(&mut self) {
        let Some((_, y)) = self.menu else {
            return;
        };
        let m = layout::menu(y);
        let f = &mut self.frame;
        art::shadow(f, m, 10, 140);
        art::fill_round_rect(f, m, 10, 0x151A30, 255);
        art::stroke_round_rect(f, m, 10, 1, 0x34406A, 255);
        for (i, item) in MenuItem::ALL.iter().enumerate() {
            let r = layout::menu_item(y, i);
            if self.hover == Some(Hit::Menu(*item)) {
                let c = if *item == MenuItem::Delete {
                    0x3A1A22
                } else {
                    0x222A4A
                };
                art::fill_round_rect(f, r, 6, c, 255);
            }
        }
    }

    fn compose_update(&mut self) {
        let d = layout::UPD_DLG;
        let permille = match &self.upd {
            UpdState::Downloading { done, total, .. } => {
                (done.saturating_mul(1000) / (*total).max(1)).min(1000) as i32
            }
            UpdState::Installing => 1000,
            _ => 0,
        };
        let working = matches!(
            self.upd,
            UpdState::Downloading { .. } | UpdState::Installing | UpdState::Checking
        );
        {
            let f = &mut self.frame;
            art::fill_rect(
                f,
                Rect::new(
                    0,
                    layout::TITLE_H,
                    MAIN_W,
                    layout::BOTTOM_Y - layout::TITLE_H,
                ),
                0x04050B,
                185,
            );
            art::shadow(f, d, 14, 120);
            art::fill_round_rect(f, d, 14, CARD, 255);
            art::stroke_round_rect(f, d, 14, 1, BORDER, 255);
            art::fill_parallelogram(f, Rect::new(d.right() - 190, d.y, 150, 4), 4, GREEN, 255);
            if let Some(m) = &self.art.play_mark {
                art::draw_over(f, m, d.x + 22, d.y + 18);
            }
            art::fill_parallelogram(f, layout::UPD_TAG, SKEW, GREEN, 255);
            let n = layout::UPD_NOTES;
            art::fill_round_rect(f, n, 10, 0x0A0D1C, 255);
            art::stroke_round_rect(f, n, 10, 1, 0x1C2340, 255);
            let bar = layout::UPD_BAR;
            art::fill_round_rect(f, bar, bar.h / 2, 0x1F2642, 255);
            if permille > 0 {
                let w = (bar.w * permille / 1000).max(bar.h);
                art::fill_round_rect_v(
                    f,
                    Rect::new(bar.right() - w, bar.y, w, bar.h),
                    bar.h / 2,
                    GREEN_TOP,
                    GREEN_BOTTOM,
                    255,
                );
            }
        }
        if working {
            art::fill_parallelogram(&mut self.frame, layout::UPD_NOW, SKEW, 0x222944, 255);
        } else {
            self.button(layout::UPD_NOW, Hit::UpdateNow, true);
        }
        let later_off = matches!(self.upd, UpdState::Installing);
        if later_off {
            art::fill_parallelogram(&mut self.frame, layout::UPD_LATER, SKEW, 0x161B33, 255);
        } else {
            self.button(layout::UPD_LATER, Hit::UpdateLater, false);
        }
    }

    fn compose_sidebar(&mut self, busy: bool) {
        let selected = self.ctx.settings.selected;
        let list = layout::LIST;
        let mut rows = Image::new(list.w, list.h, 0xFF00_0000 | SIDEBAR_BG);
        let visible: Vec<(usize, usize)> = self
            .ctx
            .settings
            .profiles
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let row = layout::profile_row(*i, self.scroll);
                row.bottom() > list.y && row.y < list.bottom()
            })
            .map(|(i, p)| (i, p.id))
            .collect();
        let row_d = layout::row_avatar(layout::profile_row(0, 0)).w;
        let mut pics: HashMap<usize, Image> = HashMap::new();
        for (i, _) in &visible {
            if let Some(rel) = self.avatars.get(*i).cloned().flatten() {
                if let Some(img) = self.avatar_img(&rel, row_d) {
                    pics.insert(*i, img);
                }
            }
        }
        for (i, p) in self.ctx.settings.profiles.iter().enumerate() {
            let row = layout::profile_row(i, self.scroll);
            if row.bottom() <= list.y || row.y >= list.bottom() {
                continue;
            }
            let local = Rect::new(row.x - list.x, row.y - list.y, row.w, row.h);
            let on = p.id == selected;
            let hov = self.hover == Some(Hit::Profile(i)) && !busy;
            if on {
                art::fill_round_rect(&mut rows, local, 8, 0x18203A, 255);
                art::fill_parallelogram(
                    &mut rows,
                    Rect::new(local.right() - 6, local.y + 8, 6, local.h - 16),
                    2,
                    GREEN,
                    255,
                );
            } else if hov {
                art::fill_round_rect(&mut rows, local, 8, 0x141A30, 255);
            }
            let trash_hot = self.hover == Some(Hit::RowDelete(i)) && !busy;
            let menu_on = self.menu.is_some_and(|m| m.0 == p.id);
            if menu_on && !on {
                art::fill_round_rect(&mut rows, local, 8, 0x141A30, 255);
            }
            let t = layout::row_trash(local);
            if trash_hot {
                art::fill_round_rect(&mut rows, t, 6, 0x3A1A22, 255);
            }
            trash_icon(
                &mut rows,
                t,
                if trash_hot { RED } else { MUTED },
                if trash_hot || on || hov { 255 } else { 120 },
            );
            let av = layout::row_avatar(local);
            match pics.get(&i) {
                Some(img) => {
                    art::fill_round_rect(&mut rows, av, av.w / 2, 0x1A2038, 255);
                    art::draw_over_alpha(&mut rows, img, av.x, av.y, if on { 255 } else { 205 });
                    if on {
                        art::stroke_round_rect(&mut rows, av, av.w / 2, 2, GREEN, 230);
                    }
                }
                None => art::fill_round_rect(
                    &mut rows,
                    av,
                    av.w / 2,
                    avatar_color(p.id),
                    if on { 255 } else { 190 },
                ),
            }
        }
        let f = &mut self.frame;
        art::fill_rect(f, layout::SIDEBAR, SIDEBAR_BG, 255);
        art::fill_rect(
            f,
            Rect::new(MAIN_W, layout::TITLE_H, 1, HEIGHT - layout::TITLE_H),
            BORDER,
            255,
        );
        art::blit(f, &rows, list.x, list.y);
        let n = self.ctx.settings.profiles.len();
        if let Some(thumb) = layout::scroll_thumb(n, self.scroll) {
            art::fill_round_rect(
                f,
                Rect::new(thumb.x, list.y, thumb.w, list.h),
                1,
                0x1A2038,
                255,
            );
            art::fill_round_rect(f, thumb, 1, GREEN, 200);
        }
        art::fill_parallelogram(f, layout::SIDEBAR_TAG, SKEW, GREEN, 255);
        let r = layout::NEW_PROFILE;
        let hov =
            (self.hover == Some(Hit::NewProfile) || self.pressed == Some(Hit::NewProfile)) && !busy;
        art::fill_parallelogram(f, r, SKEW, if hov { 0x1E2A40 } else { 0x141A30 }, 255);
        art::fill_parallelogram(
            f,
            Rect::new(r.x, r.bottom() - 2, r.w - 2, 2),
            2,
            GREEN,
            if hov { 255 } else { 150 },
        );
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
        self.tag(layout::HOME_TAG, GREEN);
        self.tag(layout::NEWS_TAG, 0xFFFFFF);
        for i in 0..strings::NEWS.len() {
            let r = layout::news_card(i);
            let f = &mut self.frame;
            art::fill_round_rect(f, r, 10, 0x0E1224, 225);
            art::stroke_round_rect(f, r, 10, 1, 0xFFFFFF, 22);
            art::fill_parallelogram(
                f,
                Rect::new(r.right() - 18 - 44, r.y + 16, 44, 6),
                4,
                if i == 2 { DEV_BLUE } else { GREEN },
                255,
            );
        }
    }

    fn compose_account(&mut self) {
        let c = layout::ACC_CARD;
        let av = layout::ACC_AVATAR;
        let pic = self
            .avatar_rel(self.ctx.settings.selected)
            .and_then(|r| self.avatar_img(&r, av.w));
        {
            let f = &mut self.frame;
            art::fill_round_rect(f, c, 12, CARD, 240);
            art::stroke_round_rect(f, c, 12, 1, BORDER, 255);
            art::fill_parallelogram(f, Rect::new(c.right() - 160, c.y, 120, 3), 3, GREEN, 255);
            match &pic {
                Some(img) => {
                    art::fill_round_rect(f, av, av.w / 2, 0x1A2038, 255);
                    art::draw_over(f, img, av.x, av.y);
                }
                None => art::fill_round_rect(
                    f,
                    av,
                    av.w / 2,
                    avatar_color(self.ctx.settings.selected),
                    255,
                ),
            }
            art::stroke_round_rect(f, av, av.w / 2, 3, GREEN, 230);
            art::fill_round_rect(f, layout::CODE_BOX, 8, 0x0A0D1C, 255);
            art::stroke_round_rect(f, layout::CODE_BOX, 8, 1, 0x3A3418, 255);
            let bar = layout::ACH_BAR;
            art::fill_round_rect(f, bar, bar.h / 2, 0x1F2642, 255);
        }
        let permille = self
            .snapshot
            .as_ref()
            .map(|s| s.achievement_permille())
            .unwrap_or(0);
        if permille > 0 {
            let bar = layout::ACH_BAR;
            let w = (bar.w * permille / 1000).max(bar.h);
            // right-to-left progress
            art::fill_round_rect_v(
                &mut self.frame,
                Rect::new(bar.right() - w, bar.y, w, bar.h),
                bar.h / 2,
                GREEN_TOP,
                GREEN_BOTTOM,
                255,
            );
        }
        self.tag(layout::ACC_LEVEL, GREEN);
        if self.restore_key().is_some() {
            self.button(layout::COPY_CODE, Hit::CopyCode, false);
        }
        for s in AccSub::ALL {
            let r = layout::acc_sub(s);
            if self.acc == s {
                self.tag(r, GREEN);
            } else {
                let hot = self.hot(Hit::AccSub(s));
                self.tag(r, if hot { 0x232B4A } else { 0x161B33 });
            }
        }
        match self.acc {
            AccSub::Manage => self.compose_manage(),
            _ => self.compose_grid(),
        }
    }

    fn compose_grid(&mut self) {
        let g = layout::GRID;
        let items: Vec<(Option<String>, bool, bool)> = self
            .tiles()
            .into_iter()
            .map(|t| {
                // the game's picture, else the fallback when that one exists
                let icon = match (&t.icon, t.fallback) {
                    (Some(rel), Some(fb)) if self.icon(rel).is_none() => Some(fb.to_string()),
                    (None, Some(fb)) => Some(fb.to_string()),
                    _ => t.icon,
                };
                (icon, t.accent, t.dim)
            })
            .collect();
        if items.is_empty() {
            let f = &mut self.frame;
            art::fill_round_rect(f, Rect::new(g.x, g.y + 10, g.w, 110), 12, CARD, 170);
            art::stroke_round_rect(f, Rect::new(g.x, g.y + 10, g.w, 110), 12, 1, BORDER, 255);
            if let Some(m) = &self.art.play_mark {
                art::draw_over_alpha(f, m, g.right() - 24 - m.w, g.y + 10 + 40, 120);
            }
            return;
        }
        let mut tiles = Image::new(g.w, g.h, 0xFF00_0000 | BG);
        // keep the background art under the grid
        for y in 0..g.h {
            let sy = g.y - layout::HERO.y + y;
            if sy < 0 || sy >= self.art.plain.h {
                continue;
            }
            let src = &self.art.plain.px[(sy * self.art.plain.w + g.x) as usize..][..g.w as usize];
            tiles.px[(y * g.w) as usize..][..g.w as usize].copy_from_slice(src);
        }
        for (i, (icon, active, dim)) in items.iter().enumerate() {
            let t = layout::tile(i, self.grid_scroll);
            if t.bottom() <= g.y || t.y >= g.bottom() {
                continue;
            }
            let local = Rect::new(t.x - g.x, t.y - g.y, t.w, t.h);
            art::fill_round_rect(&mut tiles, local, 10, CARD, if *dim { 170 } else { 245 });
            art::stroke_round_rect(
                &mut tiles,
                local,
                10,
                1,
                if *active { GREEN } else { BORDER },
                255,
            );
            let ib = layout::tile_icon(local);
            art::fill_round_rect(&mut tiles, ib, 8, 0x0A0D1C, 255);
            let img = icon.as_deref().and_then(|rel| self.icon(rel).cloned());
            match img {
                Some(img) => art::draw_over_alpha(
                    &mut tiles,
                    &img,
                    ib.x + (ib.w - img.w) / 2,
                    ib.y + (ib.h - img.h) / 2,
                    if *dim { 80 } else { 255 },
                ),
                None => {
                    art::fill_parallelogram(
                        &mut tiles,
                        ib.inset(12),
                        4,
                        if self.acc == AccSub::Heroes {
                            GOLD
                        } else {
                            GREEN
                        },
                        if *dim { 70 } else { 200 },
                    );
                }
            }
        }
        art::blit(&mut self.frame, &tiles, g.x, g.y);
        let n = items.len();
        let max = layout::grid_max_scroll(n);
        if max > 0 {
            let track = Rect::new(g.x - 10, g.y, 3, g.h);
            let h = (g.h * g.h / (g.h + max)).max(20);
            let y = g.y + (g.h - h) * self.grid_scroll / max;
            art::fill_round_rect(&mut self.frame, track, 1, 0x1A2038, 255);
            art::fill_round_rect(&mut self.frame, Rect::new(track.x, y, 3, h), 1, GREEN, 200);
        }
    }

    fn compose_manage(&mut self) {
        {
            let f = &mut self.frame;
            let nb = layout::NAME_BOX;
            art::fill_round_rect(f, nb, 8, CARD, 255);
            art::stroke_round_rect(f, nb, 8, 1, 0x34406A, 255);
            for card in [layout::CARD_DEVICE, layout::CARD_FOLDER] {
                art::fill_round_rect(f, card, 10, CARD, 235);
                art::stroke_round_rect(f, card, 10, 1, BORDER, 255);
            }
        }
        self.button(layout::SAVE_NAME, Hit::SaveName, false);
        if self.account.device.is_some() {
            self.button(
                layout::card_button(layout::CARD_DEVICE),
                Hit::CopyDevice,
                false,
            );
        }
        if self.account.folder.as_ref().is_some_and(|p| p.is_dir()) {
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
        art::fill_parallelogram(
            &mut self.frame,
            d,
            SKEW,
            if hot { 0x4A1A22 } else { 0x26141B },
            255,
        );
        art::fill_parallelogram(
            &mut self.frame,
            Rect::new(d.x, d.bottom() - 2, d.w - 2, 2),
            2,
            RED,
            255,
        );
    }

    fn compose_settings(&mut self) {
        self.tag(layout::PAGE_TAG, GREEN);
        for s in SetSub::ALL {
            let r = layout::set_sub(s);
            if self.set == s {
                self.tag(r, GREEN);
            } else {
                let hot = self.hot(Hit::SetSub(s));
                self.tag(r, if hot { 0x232B4A } else { 0x161B33 });
            }
        }
        match self.set {
            SetSub::General => self.compose_general(),
            SetSub::Display => self.compose_display(),
            SetSub::Debug => self.compose_debug(),
        }
    }

    /// Mode / resolution selections of the display page.
    fn display_selection(&self) -> (usize, usize) {
        let s = &self.ctx.settings;
        let mode = layout::MODES
            .iter()
            .position(|m| *m == s.window)
            .unwrap_or(0);
        let res = RESOLUTIONS
            .iter()
            .position(|r| *r == s.window_size)
            .unwrap_or(RESOLUTIONS.len());
        (mode, res)
    }

    fn display_segments(&mut self, row: Rect, hits: &[Hit], selected: usize, dim: bool) {
        let n = hits.len();
        let all = Rect::new(
            layout::disp_segment(row, n - 1, n).x,
            layout::disp_segment(row, 0, n).y,
            layout::disp_segment(row, 0, n).right() - layout::disp_segment(row, n - 1, n).x,
            layout::disp_segment(row, 0, n).h,
        );
        art::fill_parallelogram(&mut self.frame, all, SKEW, 0x080A14, 255);
        for (i, hit) in hits.iter().enumerate() {
            let seg = layout::disp_segment(row, i, n).inset(3);
            let hov = self.hover == Some(*hit) && !self.busy();
            if selected == i {
                art::fill_parallelogram_v(
                    &mut self.frame,
                    seg,
                    SKEW - 2,
                    GREEN_TOP,
                    GREEN_BOTTOM,
                    if dim { 110 } else { 255 },
                );
            } else if hov {
                art::fill_parallelogram(&mut self.frame, seg, SKEW - 2, 0x1E2542, 255);
            }
        }
    }

    fn compose_display(&mut self) {
        let (mode, res) = self.display_selection();
        let full = self.ctx.settings.window == WindowMode::Fullscreen;
        for row in [layout::DISP_MODE, layout::DISP_RES, layout::DISP_CUSTOM] {
            let f = &mut self.frame;
            art::fill_round_rect(f, row, 12, CARD, 225);
            art::stroke_round_rect(f, row, 12, 1, BORDER, 255);
        }
        let modes: Vec<Hit> = layout::MODES.iter().map(|m| Hit::Mode(*m)).collect();
        self.display_segments(layout::DISP_MODE, &modes, mode, false);
        let mut sizes: Vec<Hit> = (0..RESOLUTIONS.len()).map(Hit::Res).collect();
        sizes.push(Hit::ResCustom);
        self.display_segments(layout::DISP_RES, &sizes, res, full);
        {
            let f = &mut self.frame;
            let b = layout::CUSTOM_BOX;
            art::fill_round_rect(f, b, 8, CARD, 255);
            art::stroke_round_rect(f, b, 8, 1, 0x34406A, 255);
        }
        self.button(layout::APPLY_SIZE, Hit::ApplySize, false);
        let r = layout::REMEMBER;
        let hot = self.hot(Hit::Remember);
        {
            let f = &mut self.frame;
            art::fill_round_rect(f, r, 12, if hot { CARD_HOT } else { CARD }, 225);
            art::stroke_round_rect(f, r, 12, 1, BORDER, 255);
        }
        let on = self.ctx.settings.remember_window;
        self.switch(layout::REMEMBER_SWITCH, on, true);
    }

    fn segment_control(&mut self, row: Rect, hits: &[Hit], selected: usize, dim: bool) {
        let n = hits.len();
        let all = Rect::new(
            layout::segment(row, n - 1, n).x,
            layout::segment(row, 0, n).y,
            layout::segment(row, 0, n).right() - layout::segment(row, n - 1, n).x,
            40,
        );
        art::fill_parallelogram(&mut self.frame, all, SKEW, 0x080A14, 255);
        for (i, hit) in hits.iter().enumerate() {
            let seg = layout::segment(row, i, n).inset(3);
            let hov = self.hover == Some(*hit) && !self.busy();
            if selected == i {
                art::fill_parallelogram_v(
                    &mut self.frame,
                    seg,
                    SKEW - 2,
                    GREEN_TOP,
                    GREEN_BOTTOM,
                    if dim { 110 } else { 255 },
                );
            } else if hov {
                art::fill_parallelogram(&mut self.frame, seg, SKEW - 2, 0x1E2542, 255);
            }
        }
    }

    fn general_rows(&self) -> [(Vec<Hit>, usize); 2] {
        let s = &self.ctx.settings;
        [
            (
                layout::SERVERS.iter().map(|x| Hit::Server(*x)).collect(),
                layout::SERVERS
                    .iter()
                    .position(|x| *x == s.server)
                    .unwrap_or(1),
            ),
            (
                layout::GRAPHICS.iter().map(|x| Hit::Graphics(*x)).collect(),
                layout::GRAPHICS
                    .iter()
                    .position(|x| *x == s.graphics)
                    .unwrap_or(0),
            ),
        ]
    }

    fn compose_general(&mut self) {
        let rows = self.general_rows();
        for (i, (hits, sel)) in rows.iter().enumerate() {
            let row = layout::setting_row(i);
            let f = &mut self.frame;
            art::fill_round_rect(f, row, 12, CARD, 225);
            art::stroke_round_rect(f, row, 12, 1, BORDER, 255);
            self.segment_control(row, hits, *sel, false);
        }
        self.button(layout::OPEN_LOGS, Hit::OpenLogs, false);
        let r = layout::AUTO_UPDATE;
        let hot = self.hot(Hit::AutoUpdate);
        {
            let f = &mut self.frame;
            art::fill_round_rect(f, r, 12, if hot { CARD_HOT } else { CARD }, 225);
            art::stroke_round_rect(f, r, 12, 1, BORDER, 255);
        }
        let on = self.ctx.settings.auto_update;
        self.switch(layout::AUTO_UPDATE_SWITCH, on, true);
    }

    fn compose_debug(&mut self) {
        let d = self.debug.clone();
        {
            let f = &mut self.frame;
            let m = layout::DBG_MASTER;
            art::fill_round_rect(f, m, 12, if d.enabled { 0x0F2A1E } else { CARD }, 235);
            art::stroke_round_rect(f, m, 12, 1, if d.enabled { GREEN } else { BORDER }, 255);
        }
        self.switch(layout::DBG_MASTER_SWITCH, d.enabled, true);
        for (i, key) in debugcfg::TOGGLES.iter().enumerate() {
            let cell = layout::debug_cell(i);
            let hot = self.hot(Hit::DebugToggle(i));
            let f = &mut self.frame;
            art::fill_round_rect(
                f,
                cell,
                10,
                if hot { CARD_HOT } else { CARD },
                if d.enabled { 235 } else { 150 },
            );
            art::stroke_round_rect(f, cell, 10, 1, BORDER, 255);
            self.switch(layout::debug_switch(cell), d.get(key), d.enabled);
        }
        {
            let f = &mut self.frame;
            let v = layout::DBG_VERBOSE;
            art::fill_round_rect(f, v, 12, CARD, if d.enabled { 235 } else { 150 });
            art::stroke_round_rect(f, v, 12, 1, BORDER, 255);
        }
        for i in 0..4u8 {
            let seg = layout::verbose_segment(i).inset(2);
            if d.verbose == i {
                art::fill_parallelogram_v(
                    &mut self.frame,
                    seg,
                    8,
                    GREEN_TOP,
                    GREEN_BOTTOM,
                    if d.enabled { 255 } else { 110 },
                );
            } else {
                let hot = self.hot(Hit::Verbose(i));
                art::fill_parallelogram(
                    &mut self.frame,
                    seg,
                    8,
                    if hot { 0x232B4A } else { 0x161B33 },
                    255,
                );
            }
        }
        self.button(layout::OPEN_CONSOLE, Hit::OpenConsole, true);
        self.button(layout::EDIT_DEBUG, Hit::EditDebugConfig, false);
        self.button(layout::DBG_OPEN_LOGS, Hit::OpenLogs, false);
    }

    fn compose_info(&mut self) {
        self.tag(layout::PAGE_TAG, GREEN);
        for (card, bg, accent, logo) in [
            (
                layout::INFO_PUBLISHER,
                BG,
                GREEN,
                self.art.play_info.clone(),
            ),
            (
                layout::INFO_DEVELOPER,
                DEV_BG,
                DEV_BLUE,
                self.art.dev_info.clone(),
            ),
        ] {
            let f = &mut self.frame;
            art::fill_round_rect(f, card, 12, bg, 250);
            art::stroke_round_rect(f, card, 12, 1, BORDER, 255);
            art::fill_parallelogram(
                f,
                Rect::new(card.right() - 140, card.y, 110, 3),
                3,
                accent,
                255,
            );
            if let Some(l) = logo {
                let b = layout::info_logo(card);
                art::draw_over(f, &l, b.x + (b.w - l.w) / 2, b.y + (b.h - l.h) / 2);
            }
            art::fill_parallelogram(f, layout::info_tag(card), SKEW, accent, 255);
        }
        let v = layout::INFO_VERSIONS;
        let f = &mut self.frame;
        art::fill_round_rect(f, v, 12, CARD, 235);
        art::stroke_round_rect(f, v, 12, 1, BORDER, 255);
        for i in 0..5 {
            let l = layout::info_line(i);
            art::fill_rect(f, Rect::new(l.x, l.bottom() + 2, l.w, 1), BORDER, 160);
        }
        if self.upd == UpdState::Checking {
            art::fill_parallelogram(&mut self.frame, layout::CHECK_UPDATE, SKEW, 0x222944, 255);
        } else {
            let avail = self.upd == UpdState::Available;
            self.button(layout::CHECK_UPDATE, Hit::CheckUpdate, avail);
        }
    }

    // -------------------------------------------------------------- texts

    fn draw_texts(&self, dc: HDC) {
        // the context menu covers whatever is under it
        let menu = self.menu.map(|(_, y)| layout::menu(y));
        // SAFETY: SaveDC / RestoreDC bracket the clip change on our memory DC.
        let saved = menu.map(|m| unsafe {
            let saved = SaveDC(dc);
            ExcludeClipRect(dc, m.x, m.y, m.right(), m.bottom());
            saved
        });
        self.draw_texts_under(dc);
        if let Some(saved) = saved {
            // SAFETY: as above.
            unsafe { RestoreDC(dc, saved) };
        }
        if let Some((_, y)) = self.menu {
            self.draw_menu(dc, y);
        }
    }

    fn draw_menu(&self, dc: HDC, y: i32) {
        let f = &self.fonts;
        for (i, item) in MenuItem::ALL.iter().enumerate() {
            let r = layout::menu_item(y, i);
            let (label, color) = match item {
                MenuItem::Rename => (strings::MENU_RENAME, TEXT),
                MenuItem::Backup => (strings::MENU_BACKUP, TEXT),
                MenuItem::Delete => (strings::MENU_DELETE, 0xFF9AA0),
            };
            gdi::text(
                dc,
                f.button,
                label,
                Rect::new(r.x + 12, r.y, r.w - 24, r.h),
                color,
                DT_RIGHT,
            );
        }
    }

    fn draw_texts_under(&self, dc: HDC) {
        let f = &self.fonts;
        let s = &self.ctx.settings;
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
        if self.intro.is_none() {
            gdi::text(
                dc,
                f.brand_small,
                concat!("v", env!("CARGO_PKG_VERSION")),
                layout::BRAND_SUB,
                MUTED,
                DT_RIGHT,
            );
        }
        for (t, label) in [
            (Tab::Home, strings::TAB_HOME),
            (Tab::Account, strings::TAB_ACCOUNT),
            (Tab::Settings, strings::TAB_SETTINGS),
            (Tab::Info, strings::TAB_INFO),
        ] {
            let c = if self.tab == t { TEXT } else { MUTED };
            gdi::text(dc, f.tab, label, layout::tab(t), c, DT_CENTER);
        }
        // sidebar
        gdi::text(
            dc,
            f.brand,
            strings::TAG_PROFILES,
            layout::SIDEBAR_TAG,
            ON_GREEN,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.small,
            &strings::profile_count(s.profiles.len()),
            layout::SIDEBAR_COUNT,
            DIM,
            DT_LEFT,
        );
        let list = layout::LIST;
        clipped(dc, list, || {
            for (i, p) in s.profiles.iter().enumerate() {
                let row = layout::profile_row(i, self.scroll);
                if row.bottom() <= list.y || row.y >= list.bottom() {
                    continue;
                }
                let on = p.id == s.selected;
                let name = self.label(i);
                let av = layout::row_avatar(row);
                if !self.has_avatar(self.avatars.get(i).and_then(|o| o.as_ref()), av.w) {
                    gdi::text(dc, f.avatar, &initial(&name, p.id), av, 0xFFFFFF, DT_CENTER);
                }
                gdi::text(
                    dc,
                    f.title,
                    &name,
                    layout::row_name(row),
                    if on { TEXT } else { SOFT },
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
        });
        gdi::text(
            dc,
            f.button,
            strings::NEW_PROFILE,
            layout::NEW_PROFILE,
            SOFT,
            DT_CENTER,
        );
        if self.upd_dialog {
            self.draw_update(dc);
        } else if self.del.is_some() {
            self.draw_delete(dc);
        } else {
            match self.tab {
                Tab::Home => self.draw_home(dc),
                Tab::Account => self.draw_account(dc),
                Tab::Settings => self.draw_settings(dc),
                Tab::Info => self.draw_info(dc),
            }
        }
        let f = &self.fonts;
        let s = &self.ctx.settings;
        // bottom bar
        let pr = layout::PLAY;
        let dy = if self.pressed == Some(Hit::Play) {
            1
        } else {
            0
        };
        match self.phase {
            Phase::Idle => {
                gdi::text(
                    dc,
                    f.play,
                    strings::PLAY,
                    Rect::new(pr.x + 60, pr.y + dy - 2, pr.w - 70, pr.h),
                    ON_GREEN,
                    DT_CENTER,
                );
                gdi::text(
                    dc,
                    f.brand_big,
                    strings::TAG_PLAY,
                    Rect::new(pr.x + 20, pr.y + dy, 70, pr.h),
                    0x0B3D21,
                    DT_LEFT,
                );
            }
            Phase::Probing => gdi::text(dc, f.title, strings::CHECKING, pr, SOFT, DT_CENTER),
            Phase::Playing => gdi::text(dc, f.title, strings::PLAYING, pr, SOFT, DT_CENTER),
        }
        let name = self.display_name(s.selected);
        let sel_avatar = self.avatar_rel(s.selected);
        if !self.has_avatar(sel_avatar.as_ref(), layout::SUMMARY_AVATAR.w) {
            gdi::text(
                dc,
                f.avatar,
                &initial(&name, s.selected),
                layout::SUMMARY_AVATAR,
                0xFFFFFF,
                DT_CENTER,
            );
        }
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
        let size = strings::resolution_label(s.window_size.0, s.window_size.1);
        let window = match s.window {
            WindowMode::Fullscreen => strings::WINDOW_FULL.to_string(),
            WindowMode::Windowed => format!("{} {size}", strings::WINDOW_WINDOWED),
            WindowMode::Borderless => format!("{} {size}", strings::WINDOW_BORDERLESS),
        };
        gdi::text(
            dc,
            f.small,
            &strings::summary(server, graphics, &window),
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
            f.brand,
            strings::TAG_HOME,
            layout::HOME_TAG,
            ON_GREEN,
            DT_CENTER,
        );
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
            SOFT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.brand,
            strings::TAG_NEWS,
            layout::NEWS_TAG,
            ON_GREEN,
            DT_CENTER,
        );
        for (i, (title, body)) in strings::NEWS.iter().enumerate() {
            let r = layout::news_card(i);
            gdi::text(
                dc,
                f.title,
                title,
                Rect::new(r.x + 16, r.y + 28, r.w - 32, 30),
                TEXT,
                DT_RIGHT,
            );
            gdi::paragraph(
                dc,
                f.small,
                body,
                Rect::new(r.x + 16, r.y + 64, r.w - 32, r.h - 72),
                MUTED,
                DT_RIGHT,
            );
        }
    }

    fn draw_account(&self, dc: HDC) {
        let f = &self.fonts;
        let snap = self.snapshot.as_ref();
        let pname = self.profile_name(self.ctx.settings.selected);
        let (title, title_color) = match snap {
            Some(s) => match s.player_name() {
                Some(n) => (n.to_string(), TEXT),
                None => match s.temporary_name() {
                    Some(t) => (t.to_string(), SOFT),
                    None => (strings::PLAYER_NO_NAME.to_string(), SOFT),
                },
            },
            None => (strings::PLAYER_NEVER_SYNCED.to_string(), SOFT),
        };
        let acc_avatar = self.avatar_rel(self.ctx.settings.selected);
        if !self.has_avatar(acc_avatar.as_ref(), layout::ACC_AVATAR.w) {
            gdi::text(
                dc,
                f.avatar,
                &initial(&pname, self.ctx.settings.selected),
                layout::ACC_AVATAR,
                0xFFFFFF,
                DT_CENTER,
            );
        }
        gdi::text(dc, f.h1, &title, layout::ACC_NAME, title_color, DT_RIGHT);
        gdi::text(
            dc,
            f.brand,
            &strings::level_value(snap.and_then(|s| s.level)),
            layout::ACC_LEVEL,
            ON_GREEN,
            DT_CENTER,
        );
        if let Some(s) = snap {
            gdi::text(
                dc,
                f.small,
                &strings::player_stats(s.gold, s.nectar, s.xp),
                layout::ACC_STATS,
                MUTED,
                DT_RIGHT,
            );
            let when = s.synced_text.clone().unwrap_or_default();
            let mut line = strings::synced(&when);
            if s.temporary_name().is_some() {
                line = format!("{}  ·  {line}", strings::NAME_TEMPORARY);
            }
            gdi::text(dc, f.small, &line, layout::ACC_SYNC, DIM, DT_RIGHT);
            gdi::text(
                dc,
                f.small,
                &strings::achievements(s.achievements_unlocked, s.achievements_total),
                layout::ACH_LABEL,
                SOFT,
                DT_RIGHT,
            );
        } else {
            gdi::text(
                dc,
                f.small,
                strings::SYNC_NEVER,
                layout::ACC_SYNC,
                DIM,
                DT_RIGHT,
            );
            gdi::text(
                dc,
                f.small,
                &strings::achievements(0, 0),
                layout::ACH_LABEL,
                DIM,
                DT_RIGHT,
            );
        }
        gdi::text(
            dc,
            f.button,
            strings::CODE_LABEL,
            layout::CODE_LABEL,
            GOLD,
            DT_LEFT,
        );
        match self.restore_key() {
            Some(k) => {
                gdi::text(dc, f.code, &k, layout::CODE_BOX, TEXT, DT_CENTER);
                gdi::text(
                    dc,
                    f.button,
                    strings::COPY,
                    layout::COPY_CODE,
                    TEXT,
                    DT_CENTER,
                );
            }
            None => {
                let msg = if self
                    .ctx
                    .settings
                    .import_dir(self.ctx.settings.selected)
                    .is_dir()
                {
                    strings::PENDING_RESTORE
                } else {
                    strings::CODE_NONE
                };
                gdi::text(dc, f.small, msg, layout::CODE_BOX, DIM, DT_CENTER);
            }
        }
        for (s, label) in [
            (AccSub::Heroes, strings::SUB_HEROES),
            (AccSub::Cards, strings::SUB_CARDS),
            (AccSub::Buildings, strings::SUB_BUILDINGS),
            (AccSub::Achievements, strings::SUB_ACHIEVEMENTS),
            (AccSub::Manage, strings::SUB_MANAGE),
        ] {
            let c = if self.acc == s { ON_GREEN } else { SOFT };
            gdi::text(dc, f.button, label, layout::acc_sub(s), c, DT_CENTER);
        }
        match self.acc {
            AccSub::Manage => self.draw_manage(dc),
            _ => self.draw_grid(dc),
        }
    }

    fn draw_grid(&self, dc: HDC) {
        let f = &self.fonts;
        let g = layout::GRID;
        if let Some(s) = &self.snapshot {
            let note = match self.acc {
                AccSub::Heroes => strings::owned_count(s.heroes.len(), s.heroes.len() as i64),
                AccSub::Cards => {
                    strings::owned_count(s.cards.len(), s.cards.iter().map(|c| c.count).sum())
                }
                AccSub::Buildings => strings::buildings_count(s.buildings.len()),
                AccSub::Achievements => {
                    let total = s.achievement_list.len() as i64;
                    let open = s.achievement_list.iter().filter(|a| !a.locked).count() as i64;
                    strings::of_count(open, total)
                }
                AccSub::Manage => String::new(),
            };
            gdi::text(dc, f.small, &note, layout::SUB_NOTE, MUTED, DT_LEFT);
        }
        let items = self.tiles();
        if items.is_empty() {
            let msg = match (&self.snapshot, self.acc) {
                (None, _) => strings::EMPTY_NOT_SYNCED,
                (Some(_), AccSub::Heroes) => strings::EMPTY_HEROES,
                (Some(_), AccSub::Buildings) => strings::EMPTY_BUILDINGS,
                (Some(_), AccSub::Achievements) => strings::EMPTY_ACHIEVEMENTS,
                (Some(_), _) => strings::EMPTY_CARDS,
            };
            gdi::paragraph(
                dc,
                f.body,
                msg,
                Rect::new(g.x + 24, g.y + 40, g.w - 24 - 80, 70),
                SOFT,
                DT_RIGHT,
            );
            return;
        }
        clipped(dc, g, || {
            for (i, it) in items.iter().enumerate() {
                let t = layout::tile(i, self.grid_scroll);
                if t.bottom() <= g.y || t.y >= g.bottom() {
                    continue;
                }
                gdi::text(
                    dc,
                    f.title,
                    &it.name,
                    layout::tile_name(t),
                    if it.dim { MUTED } else { TEXT },
                    DT_RIGHT,
                );
                gdi::text(
                    dc,
                    f.small,
                    &it.sub,
                    layout::tile_sub(t),
                    if it.accent {
                        GREEN
                    } else if it.dim {
                        DIM
                    } else {
                        MUTED
                    },
                    DT_RIGHT,
                );
            }
        });
    }

    fn draw_manage(&self, dc: HDC) {
        let f = &self.fonts;
        gdi::text(
            dc,
            f.button,
            strings::NAME_LABEL,
            layout::NAME_LABEL,
            SOFT,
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
        let d = layout::CARD_DEVICE;
        gdi::text(
            dc,
            f.button,
            strings::DEVICE_ID,
            layout::card_label(d),
            SOFT,
            DT_RIGHT,
        );
        match &self.account.device {
            Some(id) => {
                gdi::text(dc, f.mono, id, layout::card_value(d), TEXT, DT_RIGHT);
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
                f.small,
                strings::DEVICE_NONE,
                layout::card_value(d),
                DIM,
                DT_RIGHT,
            ),
        }
        let fo = layout::CARD_FOLDER;
        gdi::text(
            dc,
            f.button,
            strings::SAVE_FOLDER,
            layout::card_label(fo),
            SOFT,
            DT_RIGHT,
        );
        match &self.account.folder {
            Some(p) => {
                gdi::path_text(
                    dc,
                    f.latin,
                    &p.display().to_string(),
                    layout::card_value(fo),
                    TEXT,
                    DT_RIGHT,
                );
                if p.is_dir() {
                    gdi::text(
                        dc,
                        f.button,
                        strings::OPEN,
                        layout::card_button(fo),
                        TEXT,
                        DT_CENTER,
                    );
                }
            }
            None => gdi::text(
                dc,
                f.small,
                strings::SAVE_FOLDER_NONE,
                layout::card_value(fo),
                DIM,
                DT_RIGHT,
            ),
        }
        gdi::text(
            dc,
            f.button,
            strings::BACKUP,
            layout::BACKUP,
            ON_GREEN,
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
            0xFF9AA0,
            DT_CENTER,
        );
    }

    fn draw_settings(&self, dc: HDC) {
        let f = &self.fonts;
        gdi::text(
            dc,
            f.brand,
            strings::TAG_SETTINGS,
            layout::PAGE_TAG,
            ON_GREEN,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.h1,
            strings::SETTINGS_TITLE,
            layout::PAGE_TITLE,
            TEXT,
            DT_RIGHT,
        );
        for (s, label) in [
            (SetSub::General, strings::SET_GENERAL),
            (SetSub::Display, strings::SET_DISPLAY),
            (SetSub::Debug, strings::SET_DEBUG),
        ] {
            let c = if self.set == s { ON_GREEN } else { SOFT };
            gdi::text(dc, f.button, label, layout::set_sub(s), c, DT_CENTER);
        }
        match self.set {
            SetSub::General => self.draw_general(dc),
            SetSub::Display => self.draw_display(dc),
            SetSub::Debug => self.draw_debug(dc),
        }
    }

    fn draw_display(&self, dc: HDC) {
        let f = &self.fonts;
        let (mode, res) = self.display_selection();
        let full = self.ctx.settings.window == WindowMode::Fullscreen;
        let rows: [(Rect, &str, &str, Vec<String>, usize); 2] = [
            (
                layout::DISP_MODE,
                strings::SET_WINDOW,
                strings::SET_WINDOW_SUB,
                layout::MODES
                    .iter()
                    .map(|m| {
                        match m {
                            WindowMode::Windowed => strings::WINDOW_WINDOWED,
                            WindowMode::Borderless => strings::WINDOW_BORDERLESS,
                            WindowMode::Fullscreen => strings::WINDOW_FULL,
                        }
                        .to_string()
                    })
                    .collect(),
                mode,
            ),
            (
                layout::DISP_RES,
                strings::SET_SCALE,
                strings::SET_SCALE_SUB,
                RESOLUTIONS
                    .iter()
                    .map(|(w, h)| strings::resolution_label(*w, *h))
                    .chain(std::iter::once(strings::RES_CUSTOM.to_string()))
                    .collect(),
                res,
            ),
        ];
        for (row, label, sub, options, sel) in rows.iter() {
            gdi::text(dc, f.title, label, layout::disp_label(*row), TEXT, DT_RIGHT);
            gdi::text(dc, f.small, sub, layout::disp_sub(*row), MUTED, DT_RIGHT);
            for (j, o) in options.iter().enumerate() {
                let dim = full && row.y == layout::DISP_RES.y;
                let c = if *sel == j {
                    ON_GREEN
                } else if dim {
                    DIM
                } else {
                    SOFT
                };
                gdi::text(
                    dc,
                    f.button,
                    o,
                    layout::disp_segment(*row, j, options.len()),
                    c,
                    DT_CENTER,
                );
            }
        }
        let c = layout::DISP_CUSTOM;
        let text_l = layout::CUSTOM_BOX.right() + 16;
        gdi::text(
            dc,
            f.title,
            strings::SET_CUSTOM,
            Rect::new(text_l, c.y + 8, c.right() - 16 - text_l, 26),
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            strings::SET_CUSTOM_SUB,
            Rect::new(text_l, c.y + 34, c.right() - 16 - text_l, 20),
            MUTED,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.button,
            strings::APPLY,
            layout::APPLY_SIZE,
            TEXT,
            DT_CENTER,
        );
        let r = layout::REMEMBER;
        let rl = layout::REMEMBER_SWITCH.right() + 20;
        gdi::text(
            dc,
            f.title,
            strings::SET_REMEMBER,
            Rect::new(rl, r.y + 6, r.right() - 16 - rl, 26),
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            strings::SET_REMEMBER_SUB,
            Rect::new(rl, r.y + 32, r.right() - 16 - rl, 22),
            MUTED,
            DT_RIGHT,
        );
        gdi::paragraph(
            dc,
            f.small,
            strings::DISP_NOTE,
            layout::DISP_NOTE,
            DIM,
            DT_RIGHT,
        );
    }

    fn draw_delete(&self, dc: HDC) {
        let Some(d) = &self.del else {
            return;
        };
        let f = &self.fonts;
        gdi::text(
            dc,
            f.brand,
            strings::TAG_DELETE,
            layout::DEL_TAG,
            0xFFFFFF,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.h1,
            &strings::delete_title(&d.name),
            layout::DEL_TITLE,
            TEXT,
            DT_RIGHT,
        );
        let mut text = strings::delete_text(&d.name, d.has_code);
        if d.last {
            text = format!("{text}\n{}", strings::DEL_LAST);
        }
        gdi::paragraph(dc, f.body, &text, layout::DEL_TEXT, SOFT, DT_RIGHT);
        let w = layout::DEL_WIPE;
        let lr = layout::DEL_WIPE_BOX.x - 12;
        gdi::text(
            dc,
            f.title,
            strings::DEL_WIPE,
            Rect::new(w.x + 14, w.y + 2, lr - w.x - 14, 24),
            if d.wipe { 0xFF9AA0 } else { TEXT },
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            strings::DEL_WIPE_SUB,
            Rect::new(w.x + 14, w.y + 24, lr - w.x - 14, 20),
            MUTED,
            DT_RIGHT,
        );
        gdi::paragraph(
            dc,
            f.small,
            if d.wipe {
                strings::DEL_WIPE_NOTE
            } else {
                strings::DEL_KEEP_NOTE
            },
            layout::DEL_NOTE,
            if d.wipe { GOLD } else { MUTED },
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.button,
            strings::BTN_DELETE,
            layout::DEL_CONFIRM,
            0xFFFFFF,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.button,
            strings::DEL_BACKUP_FIRST,
            layout::DEL_BACKUP,
            TEXT,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.button,
            strings::BTN_CANCEL,
            layout::DEL_CANCEL,
            TEXT,
            DT_CENTER,
        );
    }

    fn draw_general(&self, dc: HDC) {
        let f = &self.fonts;
        let rows: [(&str, &str, Vec<String>); 2] = [
            (
                strings::SET_SERVER,
                strings::SET_SERVER_SUB,
                vec![
                    strings::SERVER_IRAN.into(),
                    strings::SERVER_AUTO.into(),
                    strings::SERVER_GLOBAL.into(),
                ],
            ),
            (
                strings::SET_GRAPHICS,
                strings::SET_GRAPHICS_SUB,
                vec![strings::GRAPHICS_AUTO.into(), strings::GRAPHICS_SAFE.into()],
            ),
        ];
        let sel = self.general_rows();
        for (i, (label, sub, options)) in rows.iter().enumerate() {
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
                let c = if sel[i].1 == j { ON_GREEN } else { SOFT };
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
        gdi::paragraph(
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
        let r = layout::AUTO_UPDATE;
        gdi::text(
            dc,
            f.title,
            strings::SET_UPDATE,
            Rect::new(r.x + 380, r.y + 6, r.w - 380 - 16, 26),
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            strings::SET_UPDATE_SUB,
            Rect::new(r.x + 96, r.y + 32, r.w - 96 - 16, 22),
            MUTED,
            DT_RIGHT,
        );
    }

    fn draw_update(&self, dc: HDC) {
        let f = &self.fonts;
        let d = layout::UPD_DLG;
        let current = env!("CARGO_PKG_VERSION");
        gdi::text(
            dc,
            f.brand,
            strings::TAG_UPDATE,
            layout::UPD_TAG,
            ON_GREEN,
            DT_CENTER,
        );
        let m = self.upd_manifest.as_ref();
        let version = m.map(|m| m.version.as_str()).unwrap_or("");
        gdi::text(
            dc,
            f.h1,
            &strings::update_title(version),
            layout::UPD_TITLE,
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            &strings::update_sub(
                current,
                m.map(|m| m.channel.as_str()).unwrap_or(""),
                m.map(|m| m.published_at.as_str()).unwrap_or(""),
            ),
            layout::UPD_SUB,
            MUTED,
            DT_RIGHT,
        );
        let n = layout::UPD_NOTES;
        gdi::text(
            dc,
            f.title,
            strings::UPDATE_NOTES,
            Rect::new(n.x + 16, n.y + 6, n.w - 32, 26),
            SOFT,
            DT_RIGHT,
        );
        let lines = update::note_lines(
            m.map(|m| m.notes_fa.as_str()).unwrap_or(""),
            layout::UPD_NOTE_LINES,
        );
        if lines.is_empty() {
            gdi::text(
                dc,
                f.body,
                strings::UPDATE_NO_NOTES,
                layout::upd_note_line(0),
                MUTED,
                DT_RIGHT,
            );
        }
        for (i, l) in lines.iter().enumerate() {
            let line = l.trim_start_matches(['-', '*', '•', ' ']);
            gdi::text(
                dc,
                f.body,
                &format!("•  {line}"),
                layout::upd_note_line(i),
                TEXT,
                DT_RIGHT,
            );
        }
        let (status, color) = match &self.upd {
            UpdState::Downloading {
                done,
                total,
                mirror,
            } => (strings::update_progress(*done, *total, *mirror), SOFT),
            UpdState::Installing => (strings::UPDATE_INSTALLING.to_string(), GREEN),
            UpdState::Failed(e) => (strings::update_failed(e), RED),
            UpdState::Checking => (strings::UPDATE_CHECKING.to_string(), SOFT),
            _ if self.installed() => (strings::UPDATE_INSTALL_NOTE.to_string(), MUTED),
            _ => (strings::UPDATE_PORTABLE_NOTE.to_string(), MUTED),
        };
        gdi::paragraph(dc, f.small, &status, layout::UPD_STATUS, color, DT_RIGHT);
        let now = match &self.upd {
            UpdState::Failed(_) => strings::UPDATE_RETRY.to_string(),
            UpdState::Downloading { done, total, .. } => {
                format!("{}٪", (done.saturating_mul(100) / (*total).max(1)).min(100))
            }
            UpdState::Installing => "…".to_string(),
            _ => strings::UPDATE_NOW.to_string(),
        };
        let working = matches!(
            self.upd,
            UpdState::Downloading { .. } | UpdState::Installing
        );
        gdi::text(
            dc,
            f.button,
            &now,
            layout::UPD_NOW,
            if working { SOFT } else { ON_GREEN },
            DT_CENTER,
        );
        let later = if matches!(self.upd, UpdState::Downloading { .. }) {
            strings::UPDATE_CANCEL
        } else {
            strings::UPDATE_LATER
        };
        gdi::text(dc, f.button, later, layout::UPD_LATER, TEXT, DT_CENTER);
        let _ = d;
    }

    fn draw_debug(&self, dc: HDC) {
        let f = &self.fonts;
        let d = &self.debug;
        let m = layout::DBG_MASTER;
        gdi::text(
            dc,
            f.title,
            strings::DEBUG_MASTER,
            Rect::new(m.x + 100, m.y + 6, m.w - 116, 26),
            TEXT,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.small,
            strings::DEBUG_MASTER_SUB,
            Rect::new(m.x + 100, m.y + 32, m.w - 116, 22),
            MUTED,
            DT_RIGHT,
        );
        let on_text = if d.enabled { "ON" } else { "OFF" };
        gdi::text(
            dc,
            f.brand,
            on_text,
            Rect::new(m.x + 82, m.y, 50, m.h),
            if d.enabled { GREEN } else { DIM },
            DT_LEFT,
        );
        for (i, (label, sub)) in strings::DEBUG_TOGGLES.iter().enumerate() {
            let cell = layout::debug_cell(i);
            let c = if d.enabled { TEXT } else { DIM };
            gdi::text(
                dc,
                f.button,
                label,
                Rect::new(cell.x + 66, cell.y + 6, cell.w - 78, 22),
                c,
                DT_RIGHT,
            );
            gdi::text(
                dc,
                f.small,
                sub,
                Rect::new(cell.x + 66, cell.y + 28, cell.w - 78, 20),
                if d.enabled { MUTED } else { DIM },
                DT_RIGHT,
            );
        }
        let v = layout::DBG_VERBOSE;
        gdi::text(
            dc,
            f.title,
            strings::DEBUG_VERBOSE,
            Rect::new(v.x + 300, v.y, v.w - 316, v.h),
            if d.enabled { TEXT } else { DIM },
            DT_RIGHT,
        );
        for (i, label) in strings::VERBOSE_LEVELS.iter().enumerate() {
            let c = if d.verbose as usize == i {
                ON_GREEN
            } else {
                SOFT
            };
            gdi::text(
                dc,
                f.button,
                label,
                layout::verbose_segment(i as u8),
                c,
                DT_CENTER,
            );
        }
        gdi::text(
            dc,
            f.button,
            strings::DEBUG_OPEN_CONSOLE,
            layout::OPEN_CONSOLE,
            ON_GREEN,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.button,
            strings::DEBUG_EDIT_FILE,
            layout::EDIT_DEBUG,
            TEXT,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.button,
            strings::OPEN_LOGS,
            layout::DBG_OPEN_LOGS,
            TEXT,
            DT_CENTER,
        );
        gdi::paragraph(
            dc,
            f.small,
            strings::DEBUG_NOTE,
            layout::DBG_NOTE,
            DIM,
            DT_RIGHT,
        );
    }

    fn draw_info(&self, dc: HDC) {
        let f = &self.fonts;
        gdi::text(
            dc,
            f.brand,
            strings::TAG_ABOUT,
            layout::PAGE_TAG,
            ON_GREEN,
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.h1,
            strings::INFO_TITLE,
            layout::PAGE_TITLE,
            TEXT,
            DT_RIGHT,
        );
        for (card, role, tag, note, tag_text) in [
            (
                layout::INFO_PUBLISHER,
                strings::INFO_PUBLISHER,
                strings::TAG_PUBLISHER,
                strings::INFO_PUBLISHER_NOTE,
                ON_GREEN,
            ),
            (
                layout::INFO_DEVELOPER,
                strings::INFO_DEVELOPER,
                strings::TAG_DEVELOPER,
                strings::INFO_DEVELOPER_NOTE,
                DEV_BG,
            ),
        ] {
            gdi::text(dc, f.title, role, layout::info_role(card), SOFT, DT_RIGHT);
            gdi::text(
                dc,
                f.brand_small,
                tag,
                layout::info_tag(card),
                tag_text,
                DT_CENTER,
            );
            gdi::text(dc, f.small, note, layout::info_note(card), MUTED, DT_LEFT);
        }
        let v = layout::INFO_VERSIONS;
        gdi::text(
            dc,
            f.title,
            strings::INFO_VERSIONS,
            Rect::new(v.x + 20, v.y + 10, v.w - 40, 28),
            TEXT,
            DT_RIGHT,
        );
        let lines = strings::info_lines(
            env!("CARGO_PKG_VERSION"),
            self.ctx.settings.profiles.len(),
            &self.ctx.install.exe_dir.display().to_string(),
            &self.ctx.settings.dir().display().to_string(),
        );
        for (i, (k, val)) in lines.iter().enumerate() {
            let l = layout::info_line(i);
            gdi::text(
                dc,
                f.body,
                k,
                Rect::new(l.right() - 240, l.y, 240, l.h),
                SOFT,
                DT_RIGHT,
            );
            gdi::path_text(
                dc,
                f.latin,
                val,
                Rect::new(l.x, l.y, l.w - 252, l.h),
                TEXT,
                DT_LEFT,
            );
        }
        gdi::text(
            dc,
            f.small,
            strings::INFO_FOOT,
            Rect::new(v.x + 20, v.bottom() - 34, v.w - 40, 24),
            DIM,
            DT_RIGHT,
        );
        let checking = self.upd == UpdState::Checking;
        let avail = self.upd == UpdState::Available;
        gdi::text(
            dc,
            f.button,
            if checking {
                strings::UPDATE_CHECKING
            } else {
                strings::CHECK_UPDATE
            },
            layout::CHECK_UPDATE,
            if avail { ON_GREEN } else { TEXT },
            DT_CENTER,
        );
        gdi::text(
            dc,
            f.small,
            &self.upd_note,
            layout::CHECK_UPDATE_NOTE,
            if avail { GREEN } else { MUTED },
            DT_LEFT,
        );
    }

    /// The intro layer: a dark veil (fading out) with the ZHUFYER PLAY title
    /// moving from the centre to the header.
    fn intro_overlay(&self) -> Option<Image> {
        let intro = self.intro.as_ref()?;
        let logo = self.art.play_title.as_ref()?;
        let ms = intro.start.elapsed().as_millis() as u64;
        let fade = (ms as f32 / INTRO_FADE as f32).min(1.0);
        let t = ease(ms.saturating_sub(INTRO_FADE + intro.hold) as f32 / INTRO_MOVE as f32);
        let veil = ((1.0 - t) * 255.0) as u32;
        let mut img = Image::new(WIDTH, HEIGHT, (veil << 24) | BG);
        // start: centred, a little low (it rises while fading in)
        let rise = ((1.0 - ease(fade)) * 24.0) as i32;
        let (sw, sh) = (logo.w, logo.h);
        let (sx, sy) = ((WIDTH - sw) / 2, (HEIGHT - sh) / 2 + rise);
        let end = layout::BRAND_LOGO;
        let ew = end.w.min(end.h * logo.w / logo.h.max(1));
        let eh = ew * logo.h / logo.w.max(1);
        let (ex, ey) = (end.right() - ew, end.y + (end.h - eh) / 2);
        let w = lerp(sw, ew, t).max(1);
        let h = lerp(sh, eh, t).max(1);
        let x = lerp(sx, ex, t);
        let y = lerp(sy, ey, t);
        let frame = if w == logo.w {
            logo.clone()
        } else {
            art::scaled(logo, w, h)
        };
        art::composite_rgba(&mut img, &frame, x, y, (ease(fade) * 255.0) as u32);
        Some(art::premultiplied(&img))
    }

    fn paint(&mut self) {
        // SAFETY: zeroed PAINTSTRUCT filled by BeginPaint; the canvases are
        // memory DCs we own; every GDI object selected is restored.
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            if hdc.is_null() {
                return;
            }
            let (sw, sh) = (px(WIDTH, self.scale), px(HEIGHT, self.scale));
            let scaled = (sw, sh) != (WIDTH, HEIGHT);
            if self.canvas.is_none() {
                self.canvas = Canvas::new(hdc, WIDTH, HEIGHT);
            }
            if scaled && self.screen.is_none() {
                self.screen = Canvas::new(hdc, sw, sh);
            }
            self.compose();
            let overlay = self.intro_overlay();
            if overlay.is_some() && self.overlay.is_none() {
                self.overlay = Canvas::new(hdc, WIDTH, HEIGHT);
            }
            let Some(mut canvas) = self.canvas.take() else {
                EndPaint(self.hwnd, &ps);
                return;
            };
            canvas.put(&self.frame);
            let mut screen = if scaled { self.screen.take() } else { None };
            {
                let target = match screen.as_mut() {
                    Some(s) => {
                        s.stretch_from(&canvas);
                        gdi::set_scale(s.dc, self.scale);
                        s
                    }
                    None => &mut canvas,
                };
                let dc = target.dc;
                self.draw_texts(dc);
                gdi::set_scale(dc, 1.0);
                if let (Some(img), Some(ov)) = (overlay.as_ref(), self.overlay.as_mut()) {
                    ov.put(img);
                    target.alpha_blend_from(ov);
                }
                BitBlt(hdc, 0, 0, target.w, target.h, dc, 0, 0, SRCCOPY);
            }
            self.canvas = Some(canvas);
            if screen.is_some() {
                self.screen = screen;
            }
            EndPaint(self.hwnd, &ps);
        }
    }
}

// ------------------------------------------------------------------ state changes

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

    fn skip_intro(&mut self) {
        if self.intro.take().is_some() {
            // SAFETY: our timer.
            unsafe { KillTimer(self.hwnd, TIMER_ANIM) };
            logf!("intro finished");
            if self.upd == UpdState::Available && !self.upd_shown && self.phase == Phase::Idle {
                self.open_update_dialog();
            }
            self.invalidate();
        }
    }

    fn on_anim(&mut self) {
        let done = self
            .intro
            .as_ref()
            .map_or(true, |i| i.start.elapsed().as_millis() as u64 >= i.total());
        if done {
            self.skip_intro();
        } else {
            self.invalidate();
        }
    }

    /// Re-reads the account files (and game snapshots) of every profile.
    fn refresh_accounts(&mut self) {
        let s = &self.ctx.settings;
        let mut selected_snapshot = None;
        let mut subtitles = Vec::with_capacity(s.profiles.len());
        let mut avatars = Vec::with_capacity(s.profiles.len());
        let mut labels = Vec::with_capacity(s.profiles.len());
        let mut label_log = Vec::new();
        let mut changed_avatars = Vec::new();
        for p in &s.profiles {
            let acc = account::read_account(&account::read_game_info(&s.game_info_file(p.id)));
            let snap = acc.folder.as_deref().and_then(snapshot::read);
            let av = snap.as_ref().and_then(|sn| sn.avatar_image.clone());
            if self.avatar_logged.get(&p.id) != Some(&av) {
                changed_avatars.push((p.id, snap.as_ref().and_then(|sn| sn.avatar_id), av.clone()));
            }
            avatars.push(av);
            // the in-game name, unless the player named the profile
            let custom = !p.name.trim().is_empty() && !strings::is_default_profile_name(&p.name);
            let game_name = snap
                .as_ref()
                .and_then(|sn| sn.player_name().or(sn.temporary_name()))
                .map(str::to_string);
            let (label, source) = match (&game_name, custom) {
                (_, true) => (p.name.clone(), "custom label".to_string()),
                (Some(n), false) => (n.clone(), format!("in-game name '{n}'")),
                (None, false) if p.name.trim().is_empty() => {
                    (strings::profile_title(p.id), "default".to_string())
                }
                (None, false) => (p.name.clone(), "default".to_string()),
            };
            if self.label_logged.get(&p.id) != Some(&source) {
                label_log.push((p.id, source));
            }
            labels.push(label);
            let sub = match &snap {
                Some(sn) if !custom && game_name.is_some() => match sn.level {
                    Some(l) => strings::level_value(Some(l)),
                    None => strings::PROFILE_SUB_PLAYED.to_string(),
                },
                Some(sn) => match (sn.player_name(), sn.level) {
                    (Some(n), Some(l)) => format!("{n}  ·  {}", strings::level_value(Some(l))),
                    (Some(n), None) => n.to_string(),
                    (None, Some(l)) => format!(
                        "{}  ·  {}",
                        strings::PROFILE_SUB_PLAYED,
                        strings::level_value(Some(l))
                    ),
                    (None, None) => strings::PROFILE_SUB_PLAYED.to_string(),
                },
                None if acc.restore_key.is_some() => strings::PROFILE_SUB_READY.to_string(),
                None if acc.folder.is_some() => strings::PROFILE_SUB_PLAYED.to_string(),
                None => strings::PROFILE_SUB_NEW.to_string(),
            };
            subtitles.push(sub);
            if p.id == s.selected {
                self.account = acc;
                selected_snapshot = snap;
            }
        }
        if !s.exists(s.selected) {
            self.account = Account::default();
        }
        self.subtitles = subtitles;
        self.avatars = avatars;
        self.labels = labels;
        for (id, source) in label_log {
            logf!("sidebar: profile {id} shown by {source}");
            self.label_logged.insert(id, source);
        }
        for (id, avatar_id, rel) in changed_avatars {
            if rel.is_some() || self.avatar_logged.contains_key(&id) {
                let found = rel.as_ref().is_some_and(|r| {
                    let base = self.ctx.install.data_dir.join(r.replace('/', "\\"));
                    base.is_file()
                        || base
                            .with_file_name(format!(
                                "{}@2x.png",
                                base.file_stem().and_then(|s| s.to_str()).unwrap_or("")
                            ))
                            .is_file()
                });
                logf!(
                    "avatar: profile {id} avatar_id {} -> {} ({})",
                    avatar_id.map_or("-".to_string(), |a| a.to_string()),
                    rel.as_deref().unwrap_or("-"),
                    if found {
                        "game asset found, shown as the profile picture"
                    } else {
                        "no picture, letter shown"
                    }
                );
            }
            self.avatar_logged.insert(id, rel);
        }
        self.snapshot = selected_snapshot;
        self.clamp_scroll();
        self.invalidate();
    }

    fn clamp_scroll(&mut self) {
        let n = self.ctx.settings.profiles.len();
        self.scroll = self.scroll.clamp(0, layout::max_scroll(n));
        let items = self.tiles().len();
        self.grid_scroll = self.grid_scroll.clamp(0, layout::grid_max_scroll(items));
    }

    /// Scrolls the sidebar so the selected profile is visible.
    fn reveal_selected(&mut self) {
        let s = &self.ctx.settings;
        if let Some(i) = s.index_of(s.selected) {
            self.scroll = layout::scroll_to_row(i, self.scroll, s.profiles.len());
        }
    }

    /// Shows the name box on the manage page with the selected profile's name.
    fn sync_edit(&mut self) {
        let name = self.profile_name(self.ctx.settings.selected);
        set_text(self.edit, &name);
        let covered = self.upd_dialog || self.del.is_some() || self.menu.is_some();
        let show = if self.tab == Tab::Account && self.acc == AccSub::Manage && !covered {
            SW_SHOW
        } else {
            SW_HIDE
        };
        // SAFETY: our edit control.
        unsafe { ShowWindow(self.edit, show) };
        self.sync_size_edit(false);
    }

    /// Shows the custom size box on the display page; `reset` puts the
    /// saved size back into it.
    fn sync_size_edit(&mut self, reset: bool) {
        let covered = self.upd_dialog || self.del.is_some() || self.menu.is_some();
        let show = self.tab == Tab::Settings && self.set == SetSub::Display && !covered;
        // SAFETY: plain query / show on our edit control.
        let visible = unsafe { IsWindowVisible(self.size_edit) } != 0;
        if reset || (show && !visible) {
            let (w, h) = self.ctx.settings.window_size;
            set_text(self.size_edit, &strings::resolution_fa(w, h));
        }
        if show != visible {
            // SAFETY: our edit control.
            unsafe { ShowWindow(self.size_edit, if show { SW_SHOW } else { SW_HIDE }) };
        }
        // a hidden box must not keep the keyboard
        // SAFETY: plain focus query / set on our own windows.
        if !show && unsafe { GetFocus() } == self.size_edit {
            unsafe { SetFocus(self.hwnd) };
        }
    }

    fn set_set(&mut self, s: SetSub) {
        if self.set != s {
            self.set = s;
            logf!("settings page {s:?}");
        }
        self.sync_size_edit(false);
        self.invalidate();
    }

    /// The custom size typed in the box.
    fn apply_size(&mut self) {
        let typed = get_raw_text(self.size_edit);
        match settings::parse_size(&typed) {
            Some(size) => {
                match self.ctx.settings.save_size(size) {
                    Ok(()) => {
                        logf!("window size {}x{} (typed)", size.0, size.1);
                        self.flash(strings::SIZE_SAVED);
                    }
                    Err(e) => logf!("saving window size: {e}"),
                }
                self.sync_size_edit(true);
            }
            None => {
                logf!("window size not understood: {typed:?}");
                self.flash(strings::SIZE_BAD);
            }
        }
        self.invalidate();
    }

    /// Opens the delete dialog of profile `id`.
    fn open_delete(&mut self, id: usize) {
        if !self.ctx.settings.exists(id) {
            return;
        }
        let acc = account::read_account(&account::read_game_info(
            &self.ctx.settings.game_info_file(id),
        ));
        let has_code = acc.restore_key.is_some()
            || acc
                .folder
                .as_deref()
                .and_then(snapshot::read)
                .is_some_and(|s| s.restore_key.is_some());
        self.menu = None;
        self.del = Some(DelDialog {
            id,
            name: self.display_name(id),
            wipe: false,
            has_code,
            last: self.ctx.settings.profiles.len() <= 1,
        });
        logf!("delete dialog: profile {id}");
        self.naming = false;
        // SAFETY: our window.
        unsafe { SetFocus(self.hwnd) };
        self.sync_edit();
        self.invalidate();
    }

    fn close_overlays(&mut self) {
        if self.del.take().is_some() {
            logf!("delete dialog closed");
        }
        self.menu = None;
        self.sync_edit();
        self.invalidate();
    }

    fn confirm_delete(&mut self) -> Vec<Deferred> {
        let Some(d) = self.del.take() else {
            return Vec::new();
        };
        let fresh = strings::profile_title(1);
        let r = self.ctx.settings.delete_profile(d.id, d.wipe, &fresh);
        let out = match r {
            Ok(done) => {
                logf!(
                    "profile {} deleted ({}; {} save item(s) removed)",
                    d.id,
                    if d.wipe {
                        "save wiped"
                    } else {
                        "game data kept"
                    },
                    done.wiped.len()
                );
                for p in &done.wiped {
                    logf!("  removed {}", p.display());
                }
                if let Some(id) = done.created {
                    logf!("last profile deleted: fresh profile {id} created");
                }
                self.flash(&strings::deleted(&d.name));
                Vec::new()
            }
            Err(e) => {
                logf!("deleting profile {}: {e}", d.id);
                vec![Deferred::Alert(
                    alert::Kind::Error,
                    strings::internal_error(&e.to_string()),
                )]
            }
        };
        let sel = self.ctx.settings.selected;
        self.select(sel);
        out
    }

    /// Backup of profile `id` (any profile, not only the selected one).
    fn backup_of(&self, id: usize) -> Vec<Deferred> {
        let acc = account::read_account(&account::read_game_info(
            &self.ctx.settings.game_info_file(id),
        ));
        let name = self.display_name(id);
        match acc.folder.filter(|p| p.is_dir()) {
            Some(folder) => vec![Deferred::Backup(id, name, folder)],
            None => vec![Deferred::Alert(
                alert::Kind::Info,
                strings::BACKUP_NOTHING.into(),
            )],
        }
    }

    /// Context menu of profile row `i`.
    fn open_menu(&mut self, i: usize) {
        let Some(id) = self.ctx.settings.profiles.get(i).map(|p| p.id) else {
            return;
        };
        let row = layout::profile_row(i, self.scroll);
        self.menu = Some((id, row.y));
        logf!("context menu: profile {id}");
        self.sync_edit();
        self.invalidate();
    }

    /// Selects profile `id` and puts the cursor in its name box.
    fn start_naming(&mut self, id: usize) {
        self.tab = Tab::Account;
        self.acc = AccSub::Manage;
        self.select(id);
        self.naming = true;
        // SAFETY: our edit control.
        unsafe {
            SetFocus(self.edit);
            SendMessageW(self.edit, 0x00B1 /* EM_SETSEL */, 0, -1);
        }
    }

    fn naming_visible(&self) -> bool {
        // SAFETY: plain query on our edit control.
        self.naming
            && self.phase == Phase::Idle
            && self.tab == Tab::Account
            && self.acc == AccSub::Manage
            && unsafe { IsWindowVisible(self.edit) } != 0
    }

    fn select(&mut self, id: usize) {
        if let Err(e) = self.ctx.settings.save_selected(id) {
            logf!("saving selected profile: {e}");
        }
        logf!("profile {id} selected");
        self.grid_scroll = 0;
        self.refresh_accounts();
        self.reveal_selected();
        self.sync_edit();
    }

    fn set_tab(&mut self, t: Tab) {
        if self.tab != t {
            self.tab = t;
            self.naming = false;
            logf!("tab {t:?}");
            if t == Tab::Settings {
                // debug.config may have been edited by hand
                self.debug = debugcfg::load(&self.debug_path);
            }
            self.refresh_accounts();
            self.sync_edit();
            self.sync_size_edit(true);
        }
    }

    fn set_acc(&mut self, s: AccSub) {
        if self.acc != s {
            self.acc = s;
            self.grid_scroll = 0;
            logf!("account page {s:?}");
        }
        self.sync_edit();
        self.invalidate();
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

    fn set_debug(&mut self, key: &str, value: &str) {
        match debugcfg::save(&self.debug_path, key, value) {
            Ok(c) => {
                logf!("debug.config: {key} = {value}");
                self.debug = c;
            }
            Err(e) => {
                logf!("writing {}: {e}", self.debug_path.display());
                self.flash(&strings::internal_error(&e.to_string()));
            }
        }
        self.invalidate();
    }

    fn debug_log_path(&self) -> PathBuf {
        console::log_path(&self.ctx.log_dir)
    }

    fn action(&mut self, hit: Hit) -> Vec<Deferred> {
        // keys go back to the window after a click anywhere but the size box
        // SAFETY: plain focus query / set on our own windows.
        if hit != Hit::ResCustom && unsafe { GetFocus() } == self.size_edit {
            unsafe { SetFocus(self.hwnd) };
        }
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
            Hit::AccSub(s) => {
                self.set_acc(s);
                return Vec::new();
            }
            Hit::SetSub(s) => {
                self.set_set(s);
                return Vec::new();
            }
            Hit::CopyCode => {
                if let Some(v) = self.restore_key() {
                    if shell::copy_text(self.hwnd, &v) {
                        self.flash(strings::COPIED);
                    }
                }
                return Vec::new();
            }
            Hit::OpenLogs => {
                shell::open(&self.ctx.log_dir);
                return Vec::new();
            }
            Hit::OpenConsole => {
                console::open(&self.debug_log_path(), true, self.fonts.ui);
                return Vec::new();
            }
            Hit::UpdateNow => return self.update_now(),
            Hit::UpdateLater => {
                self.update_later();
                return Vec::new();
            }
            Hit::EditDebugConfig => {
                if !self.debug_path.is_file() {
                    if let Err(e) = std::fs::write(&self.debug_path, debugcfg::DEFAULT_TEXT) {
                        logf!("creating {}: {e}", self.debug_path.display());
                    }
                }
                shell::edit_text(&self.debug_path);
                return Vec::new();
            }
            _ => {}
        }
        if self.busy() {
            return Vec::new();
        }
        logf!("action {:?}", hit);
        match hit {
            Hit::Profile(i) => {
                if let Some(id) = self.ctx.settings.profiles.get(i).map(|p| p.id) {
                    self.select(id);
                }
            }
            Hit::NewProfile => {
                let id = self.ctx.settings.next_id();
                match self
                    .ctx
                    .settings
                    .create_profile(&strings::profile_title(id))
                {
                    Ok(id) => {
                        logf!(
                            "profile {id} created ({} profiles)",
                            self.ctx.settings.profiles.len()
                        );
                        self.start_naming(id);
                    }
                    Err(e) => {
                        logf!("creating a profile: {e}");
                        return vec![Deferred::Alert(
                            alert::Kind::Info,
                            format!("{}\n\n{e}", strings::ALL_PROFILES_EXIST),
                        )];
                    }
                }
            }
            Hit::Server(choice) => {
                if let Err(e) = self.ctx.settings.save_server(choice) {
                    logf!("saving server choice: {e}");
                }
            }
            Hit::Graphics(choice) => {
                if let Err(e) = self.ctx.settings.save_graphics(choice) {
                    logf!("saving graphics choice: {e}");
                }
            }
            Hit::Mode(mode) => match self.ctx.settings.save_window(mode) {
                Ok(()) => logf!("window mode {}", mode.as_str()),
                Err(e) => logf!("saving window mode: {e}"),
            },
            Hit::Res(i) => {
                if let Some(size) = RESOLUTIONS.get(i).copied() {
                    match self.ctx.settings.save_size(size) {
                        Ok(()) => logf!("window size {}x{}", size.0, size.1),
                        Err(e) => logf!("saving window size: {e}"),
                    }
                    self.sync_size_edit(true);
                }
            }
            Hit::ResCustom => {
                // SAFETY: our edit control.
                unsafe {
                    SetFocus(self.size_edit);
                    SendMessageW(self.size_edit, 0x00B1 /* EM_SETSEL */, 0, -1);
                }
            }
            Hit::ApplySize => self.apply_size(),
            Hit::Remember => {
                let on = !self.ctx.settings.remember_window;
                match self.ctx.settings.save_remember(on) {
                    Ok(()) => logf!("remember window place: {on}"),
                    Err(e) => logf!("saving window setting: {e}"),
                }
            }
            Hit::RowDelete(i) => {
                if let Some(id) = self.ctx.settings.profiles.get(i).map(|p| p.id) {
                    self.open_delete(id);
                }
            }
            Hit::Menu(item) => {
                let Some((id, _)) = self.menu.take() else {
                    return Vec::new();
                };
                self.sync_edit();
                logf!("context menu: {item:?} profile {id}");
                match item {
                    MenuItem::Rename => self.start_naming(id),
                    MenuItem::Backup => return self.backup_of(id),
                    MenuItem::Delete => self.open_delete(id),
                }
            }
            Hit::DelConfirm => return self.confirm_delete(),
            Hit::DelCancel => self.close_overlays(),
            Hit::DelWipe => {
                if let Some(d) = self.del.as_mut() {
                    d.wipe = !d.wipe;
                    logf!("delete dialog: wipe save {}", d.wipe);
                }
            }
            Hit::DelBackup => {
                if let Some(id) = self.del.as_ref().map(|d| d.id) {
                    return self.backup_of(id);
                }
            }
            Hit::DebugMaster => {
                let on = !self.debug.enabled;
                self.set_debug("enabled", if on { "1" } else { "0" });
            }
            Hit::DebugToggle(i) => {
                if let Some(key) = debugcfg::TOGGLES.get(i) {
                    let on = !self.debug.get(key);
                    self.set_debug(key, if on { "1" } else { "0" });
                }
            }
            Hit::Verbose(v) => self.set_debug("verbose", &v.to_string()),
            Hit::AutoUpdate => {
                let on = !self.ctx.settings.auto_update;
                match self.ctx.settings.save_auto_update(on) {
                    Ok(()) => logf!("update: automatic check {}", if on { "on" } else { "off" }),
                    Err(e) => logf!("saving update setting: {e}"),
                }
            }
            Hit::CheckUpdate => {
                if self.upd == UpdState::Available && self.upd_manifest.is_some() {
                    self.open_update_dialog();
                } else {
                    self.check_update(true);
                }
            }
            Hit::SaveName => self.save_name(),
            Hit::CopyDevice => {
                if let Some(v) = self.account.device.clone() {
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
            Hit::Backup => return self.backup_of(self.ctx.settings.selected),
            Hit::Restore => return vec![Deferred::Restore],
            Hit::Delete => self.open_delete(self.ctx.settings.selected),
            Hit::Play => return self.start(),
            _ => {}
        }
        self.invalidate();
        Vec::new()
    }

    fn start(&mut self) -> Vec<Deferred> {
        if self.tab == Tab::Account && self.acc == AccSub::Manage {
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
        // debug.config is read again for every session (edited by hand too)
        self.debug = debugcfg::load(&self.debug_path);
        let debug_log = self.debug_log_path();
        // debug mode: the workbench (console | game | inspector) opens first,
        // its loopback bridge's port and token go to the game
        let mut host: isize = 0;
        let mut bridge: Option<(u16, String)> = None;
        if self.debug.wants_console() {
            let s = &self.ctx.settings;
            let aspect = if s.window_size.0 > 0 && s.window_size.1 > 0 {
                s.window_size
            } else {
                (1280, 720)
            };
            logf!("debug mode on: opening the debug workbench");
            match workbench::open(workbench::Spec {
                data_dir: self.ctx.install.data_dir.clone(),
                log_dir: self.ctx.log_dir.clone(),
                debug_path: self.debug_path.clone(),
                info_file: info_file.clone(),
                aspect,
                lua_eval: self.debug.lua_eval(),
            }) {
                Some((h, port, token)) => {
                    host = h as isize;
                    bridge = Some((port, token));
                }
                None => {
                    logf!("debug workbench unavailable: the plain debug console opens instead");
                    console::open(&debug_log, false, self.fonts.ui);
                }
            }
        }
        let spec = LaunchSpec {
            install: &self.ctx.install,
            profile: id,
            server,
            log_dir: &self.ctx.log_dir,
            software_gl: self.software_gl,
            window: self.ctx.settings.window,
            info_file: &info_file,
            import_dir: &import_dir,
            debug_config: &self.debug_path,
            debug_log: &debug_log,
            bridge,
            lua_eval: self.debug.lua_eval(),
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
        let s = &self.ctx.settings;
        let place = engine::Placement {
            mode: s.window,
            size: s.window_size,
            saved: s.window_rect.filter(|_| s.remember_window),
            host,
        };
        logf!(
            "game window: {} {}x{} remember {} ({})",
            place.mode.as_str(),
            place.size.0,
            place.size.1,
            s.remember_window,
            match place.saved {
                Some(r) => format!("client {}x{} at {},{}", r.w, r.h, r.x, r.y),
                None => "centred".into(),
            }
        );
        std::thread::spawn(move || {
            let outcome = engine::supervise(child, place, || {
                alert::warning(std::ptr::null_mut(), &strings::game_hung(&log_dir))
            });
            post_box(hwnd as HWND, WM_GAME_ENDED, Box::new(outcome));
        });
        Vec::new()
    }

    fn on_game_ended(&mut self, o: Outcome) -> Vec<Deferred> {
        workbench::game_ended();
        self.set_busy(Phase::Idle);
        self.set_status(strings::STATUS_ENDED);
        if o.window != self.ctx.settings.window {
            // F11 is for this session; the chosen mode stays
            logf!(
                "session ended in {} (chosen: {})",
                o.window.as_str(),
                self.ctx.settings.window.as_str()
            );
        }
        if self.ctx.settings.remember_window {
            if let Some(r) = o.rect {
                match self.ctx.settings.save_rect(Some(r)) {
                    Ok(()) => logf!(
                        "window place remembered: client {}x{} at {},{}",
                        r.w,
                        r.h,
                        r.x,
                        r.y
                    ),
                    Err(e) => logf!("saving window place: {e}"),
                }
            }
        }
        if self.debug.enabled && !self.debug.log_to_file {
            // session-only debug stream: the console keeps what it read
            let p = self.debug_log_path();
            if std::fs::remove_file(&p).is_ok() {
                logf!("debug stream {} removed (log_to_file = 0)", p.display());
            }
        }
        self.refresh_accounts();
        // SAFETY: our window.
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
            SetForegroundWindow(self.hwnd);
        }
        if self.upd == UpdState::Available && !self.upd_shown {
            self.open_update_dialog();
        }
        logf!(
            "session ended (code {:?}, {} s, window seen: {}) - back to the launcher",
            o.exit_code,
            o.ran_for.as_secs(),
            o.window_seen
        );
        match &self.snapshot {
            Some(s) => logf!(
                "profile snapshot: name {:?} level {:?} cards {} ({} kinds) heroes {} achievements {}/{} synced {:?}",
                s.name,
                s.level,
                s.cards_total,
                s.cards.len(),
                s.heroes.len(),
                s.achievements_unlocked,
                s.achievements_total,
                s.synced_text
            ),
            None => logf!("profile snapshot: none yet"),
        }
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

    // ---------------------------------------------------------------- auto-update

    /// Fetches the release manifest on a worker thread (`manual`: from the
    /// info tab, so the result is reported even when there is no update).
    fn check_update(&mut self, manual: bool) {
        if matches!(
            self.upd,
            UpdState::Checking | UpdState::Downloading { .. } | UpdState::Installing
        ) {
            return;
        }
        let env = std::env::var("FRUITCRAFT_UPDATE_URL").ok();
        let Some(url) = update::manifest_url(env.as_deref()) else {
            logf!("update: checks switched off (FRUITCRAFT_UPDATE_URL)");
            if manual {
                self.flash(&strings::update_check_failed("off"));
            }
            return;
        };
        logf!(
            "update: checking {url} ({})",
            if manual { "manual" } else { "at start" }
        );
        self.upd = UpdState::Checking;
        self.invalidate();
        let hwnd = self.hwnd as isize;
        std::thread::spawn(move || {
            let result = http::get_text(&url, 256 * 1024, 8000).and_then(|t| update::parse(&t));
            post_box(
                hwnd as HWND,
                WM_UPDATE_CHECKED,
                Box::new(UpdChecked { manual, result }),
            );
        });
    }

    fn on_update_checked(&mut self, c: UpdChecked) {
        let current = env!("CARGO_PKG_VERSION");
        match c.result {
            Ok(m) if update::is_newer(&m.version, current) => {
                logf!(
                    "update: version {} available (current {current}; setup {}, zip {})",
                    m.version,
                    m.setup.as_ref().map_or("-".into(), |a| a.urls.join(" | ")),
                    m.windows_zip
                        .as_ref()
                        .map_or("-".into(), |a| a.urls.join(" | "))
                );
                let changed = self.upd_manifest.as_ref().map(|o| &o.version) != Some(&m.version);
                self.upd_note = strings::update_title(&m.version);
                self.upd_manifest = Some(m);
                if changed {
                    self.upd_shown = false;
                }
                if self.update_asset().is_none() {
                    logf!("update: no usable download for this copy in the manifest");
                    self.upd = UpdState::None;
                    if c.manual {
                        self.flash(&strings::update_check_failed("no download"));
                    }
                } else {
                    self.upd = UpdState::Available;
                    self.set_status(&strings::update_available_status(
                        &self
                            .upd_manifest
                            .as_ref()
                            .map(|m| m.version.clone())
                            .unwrap_or_default(),
                    ));
                    // after the intro (see skip_intro) and never over a running game
                    if self.phase == Phase::Idle
                        && self.intro.is_none()
                        && (c.manual || !self.upd_shown)
                    {
                        self.open_update_dialog();
                    }
                }
            }
            Ok(m) => {
                logf!(
                    "update: up to date (latest {}, current {current})",
                    m.version
                );
                self.upd = UpdState::None;
                self.upd_note = strings::update_up_to_date(current);
                if c.manual {
                    self.flash(&strings::update_up_to_date(current));
                }
            }
            Err(e) => {
                logf!("update: check failed: {e}");
                self.upd = UpdState::None;
                self.upd_note = strings::update_check_failed(&e);
                if c.manual {
                    self.flash(&strings::update_check_failed(&e));
                }
            }
        }
        self.invalidate();
    }

    fn open_update_dialog(&mut self) {
        self.upd_dialog = true;
        self.upd_shown = true;
        self.naming = false;
        self.hover = None;
        logf!("update: dialog shown");
        self.sync_edit();
        self.invalidate();
    }

    fn update_later(&mut self) {
        match self.upd {
            UpdState::Installing => return,
            UpdState::Downloading { .. } => {
                logf!("update: download cancelled");
                self.upd_cancel.store(true, Ordering::Relaxed);
                return;
            }
            _ => {}
        }
        self.upd_dialog = false;
        logf!("update: dialog closed (later)");
        if let Some(m) = &self.upd_manifest {
            let v = m.version.clone();
            self.set_status(&strings::update_available_status(&v));
        }
        self.sync_edit();
        self.invalidate();
    }

    fn update_now(&mut self) -> Vec<Deferred> {
        if !matches!(self.upd, UpdState::Available | UpdState::Failed(_)) {
            return Vec::new();
        }
        let Some(asset) = self.update_asset() else {
            return Vec::new();
        };
        let dir = std::env::temp_dir().join("FruitcraftUpdate");
        self.upd_cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.upd_cancel.clone();
        self.upd = UpdState::Downloading {
            done: 0,
            total: asset.size,
            mirror: 0,
        };
        logf!(
            "update: download {} ({} bytes, sha256 {}) into {}",
            asset.file_name,
            asset.size,
            asset.sha256,
            dir.display()
        );
        self.invalidate();
        let hwnd = self.hwnd as isize;
        std::thread::spawn(move || {
            let mut last = (u64::MAX, usize::MAX);
            let result = http::download(&asset, &dir, &cancel, |done, total, mirror| {
                let step = (done.saturating_mul(200) / total.max(1), mirror);
                if step != last {
                    last = step;
                    post_box(
                        hwnd as HWND,
                        WM_UPDATE_PROGRESS,
                        Box::new(UpdProgress {
                            done,
                            total,
                            mirror,
                        }),
                    );
                }
            });
            post_box(hwnd as HWND, WM_UPDATE_DONE, Box::new(result));
        });
        Vec::new()
    }

    fn on_update_progress(&mut self, p: UpdProgress) {
        if matches!(self.upd, UpdState::Downloading { .. }) {
            self.upd = UpdState::Downloading {
                done: p.done,
                total: p.total,
                mirror: p.mirror,
            };
            self.invalidate();
        }
    }

    fn on_update_done(&mut self, r: Result<PathBuf, String>) -> Vec<Deferred> {
        match r {
            Ok(path) if self.installed() => {
                self.upd = UpdState::Installing;
                self.invalidate();
                vec![Deferred::RunSetup(path, self.ctx.install.exe_dir.clone())]
            }
            Ok(path) => {
                self.upd = UpdState::None;
                self.upd_dialog = false;
                self.sync_edit();
                self.invalidate();
                if let Some(dir) = path.parent() {
                    shell::open(dir);
                }
                vec![Deferred::Alert(
                    alert::Kind::Info,
                    strings::update_zip_ready(&path.display().to_string()),
                )]
            }
            Err(e) if e == "cancelled" => {
                self.upd = UpdState::Available;
                self.upd_dialog = false;
                self.sync_edit();
                self.invalidate();
                Vec::new()
            }
            Err(e) => {
                logf!("update: failed: {e}");
                self.upd = UpdState::Failed(e);
                self.invalidate();
                Vec::new()
            }
        }
    }

    fn scroll_by(&mut self, x: i32, y: i32, dy: i32) {
        if layout::LIST.contains(x, y) || layout::SIDEBAR.contains(x, y) {
            let n = self.ctx.settings.profiles.len();
            self.scroll = (self.scroll + dy).clamp(0, layout::max_scroll(n));
        } else if self.tab == Tab::Account && self.acc != AccSub::Manage {
            let n = self.tiles().len();
            self.grid_scroll = (self.grid_scroll + dy).clamp(0, layout::grid_max_scroll(n));
        }
        self.hover = self.hit_at(x, y);
        self.invalidate();
    }

    fn on_key(&mut self, key: u16) -> Vec<Deferred> {
        if self.intro.is_some() {
            self.skip_intro();
            if key == VK_ESCAPE {
                return Vec::new();
            }
        }
        if self.upd_dialog {
            return match key {
                k if k == VK_RETURN => self.action(Hit::UpdateNow),
                k if k == VK_ESCAPE => self.action(Hit::UpdateLater),
                _ => Vec::new(),
            };
        }
        if self.del.is_some() {
            return match key {
                k if k == VK_RETURN => self.action(Hit::DelConfirm),
                k if k == VK_ESCAPE => self.action(Hit::DelCancel),
                _ => Vec::new(),
            };
        }
        if self.menu.is_some() {
            self.close_overlays();
            if key == VK_ESCAPE {
                return Vec::new();
            }
        }
        match key {
            KEY_SIZE_ENTER => {
                self.apply_size();
                Vec::new()
            }
            k if k == VK_DELETE => {
                if self.phase == Phase::Idle {
                    self.open_delete(self.ctx.settings.selected);
                }
                Vec::new()
            }
            KEY_EDIT_ENTER => {
                self.naming = false;
                self.save_name();
                // SAFETY: our window.
                unsafe { SetFocus(self.hwnd) };
                Vec::new()
            }
            KEY_NEW_PROFILE => self.action(Hit::NewProfile),
            k if k == VK_RETURN && self.naming_visible() => {
                // focus left the name box (window re-activated): still the name
                self.naming = false;
                self.save_name();
                // SAFETY: our window.
                unsafe { SetFocus(self.hwnd) };
                Vec::new()
            }
            k if k == VK_RETURN => self.action(Hit::Play),
            k if k == VK_ESCAPE => {
                self.naming = false;
                // SAFETY: our window.
                unsafe { SetFocus(self.hwnd) };
                self.sync_edit();
                Vec::new()
            }
            k if k == VK_TAB => {
                self.set_tab(self.tab.next());
                Vec::new()
            }
            k if (u16::from(b'1')..=u16::from(b'5')).contains(&k) => {
                let i = (k - u16::from(b'1')) as usize;
                match self.tab {
                    Tab::Account => {
                        if let Some(s) = AccSub::ALL.get(i) {
                            self.set_acc(*s);
                        }
                    }
                    Tab::Settings => {
                        if let Some(s) = SetSub::ALL.get(i) {
                            self.set_set(*s);
                        }
                    }
                    _ => {}
                }
                Vec::new()
            }
            k if k == VK_PRIOR || k == VK_NEXT => {
                let d = if k == VK_PRIOR { -200 } else { 200 };
                let g = layout::GRID;
                self.scroll_by(g.x + 1, g.y + 1, d);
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
        let hit = layout::hit_test(x, y, &self.view())?;
        // buttons that are not drawn are not clickable
        let shown = match hit {
            Hit::CopyCode => self.restore_key().is_some(),
            Hit::CopyDevice => self.account.device.is_some(),
            Hit::OpenFolder => self.account.folder.as_ref().is_some_and(|p| p.is_dir()),
            _ => true,
        };
        shown.then_some(hit)
    }

    fn to_logical(&self, x: i32, y: i32) -> (i32, i32) {
        (
            (x as f32 / self.scale).floor() as i32,
            (y as f32 / self.scale).floor() as i32,
        )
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
                            ui.tab = Tab::Account;
                            ui.acc = AccSub::Manage;
                            ui.select(id);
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
            Deferred::RunSetup(setup, dir) => {
                let started = std::process::Command::new(&setup)
                    .args(["--silent", "--update", "--launch", "--wait-pid"])
                    .arg(std::process::id().to_string())
                    .arg("--dir")
                    .arg(&dir)
                    .current_dir(setup.parent().unwrap_or(&dir))
                    .spawn();
                match started {
                    Ok(child) => {
                        logf!(
                            "update: started {} --silent --update --launch --wait-pid {} --dir {} (pid {}); closing the launcher",
                            setup.display(),
                            std::process::id(),
                            dir.display(),
                            child.id()
                        );
                        // SAFETY: our window; WM_DESTROY posts the quit message.
                        unsafe { DestroyWindow(hwnd) };
                    }
                    Err(e) => {
                        logf!("update: could not start {}: {e}", setup.display());
                        with_ui(|ui| {
                            ui.upd = UpdState::Failed(e.to_string());
                            ui.invalidate();
                        });
                    }
                }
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
                let (x, y) = ui.to_logical(pt.x, pt.y);
                if ui.intro.is_none() && layout::is_caption(x, y) && ui.hit_at(x, y).is_none() {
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
            let (x, y) = ui.to_logical(x, y);
            ui.on_mouse_move(x, y);
            0
        }),
        WM_MOUSEWHEEL => with_ui(|ui| {
            let (sx, sy) = xy(lparam);
            let mut pt = windows_sys::Win32::Foundation::POINT { x: sx, y: sy };
            // SAFETY: valid point for our window.
            unsafe { ScreenToClient(hwnd, &mut pt) };
            let (x, y) = ui.to_logical(pt.x, pt.y);
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            ui.scroll_by(x, y, -delta * 56 / 120);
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
        // keep the name box focused across deactivation (Alt+Tab, the game)
        WM_ACTIVATE => with_ui(|ui| {
            if (wparam & 0xFFFF) != 0 && ui.naming_visible() {
                // SAFETY: our edit control.
                unsafe { SetFocus(ui.edit) };
                Some(0)
            } else {
                None
            }
        })
        .flatten(),
        WM_LBUTTONDOWN => with_ui(|ui| {
            ui.naming = false;
            if ui.intro.is_some() {
                ui.skip_intro();
                return 0;
            }
            let (x, y) = xy(lparam);
            let (x, y) = ui.to_logical(x, y);
            ui.pressed = ui.hit_at(x, y);
            if ui.pressed.is_none() && ui.menu.is_some() {
                // a click outside the context menu closes it
                ui.close_overlays();
                return 0;
            }
            // SAFETY: our window.
            unsafe { SetCapture(hwnd) };
            ui.invalidate();
            0
        }),
        WM_LBUTTONUP => with_ui(|ui| {
            let (x, y) = xy(lparam);
            let (x, y) = ui.to_logical(x, y);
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
        WM_RBUTTONUP => with_ui(|ui| {
            if ui.intro.is_some() || ui.busy() || ui.upd_dialog || ui.del.is_some() {
                return 0;
            }
            let (x, y) = xy(lparam);
            let (x, y) = ui.to_logical(x, y);
            if ui.menu.is_some() {
                ui.close_overlays();
            }
            match ui.hit_at(x, y) {
                Some(Hit::Profile(i)) | Some(Hit::RowDelete(i)) => ui.open_menu(i),
                _ => {}
            }
            0
        }),
        WM_TIMER if wparam == TIMER_ANIM => with_ui(|ui| {
            ui.on_anim();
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
        WM_UPDATE_CHECKED => {
            // SAFETY: posted by post_box with a Box<UpdChecked>.
            let c = unsafe { Box::from_raw(lparam as *mut UpdChecked) };
            with_ui(|ui| {
                ui.on_update_checked(*c);
                0
            })
        }
        WM_UPDATE_PROGRESS => {
            // SAFETY: posted by post_box with a Box<UpdProgress>.
            let p = unsafe { Box::from_raw(lparam as *mut UpdProgress) };
            with_ui(|ui| {
                ui.on_update_progress(*p);
                0
            })
        }
        WM_UPDATE_DONE => {
            // SAFETY: posted by post_box with a Box<Result<PathBuf, String>>.
            let r = unsafe { Box::from_raw(lparam as *mut Result<PathBuf, String>) };
            with_ui(|ui| {
                deferred = ui.on_update_done(*r);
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
