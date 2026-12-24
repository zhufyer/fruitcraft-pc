//! The setup window: borderless and dark, the game's art and logo with the
//! steps on the left, the page on the right (Persian, right-to-left text).
use crate::art::{self, Image};
use crate::gdi::{self, Canvas, DT_CENTER, DT_LEFT, DT_RIGHT};
use crate::geom::Rect;
use crate::install::{self, Options, Package, Progress};
use crate::{strings, winsys, Args};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, EndPaint, InvalidateRect, ScreenToClient, UpdateWindow, HDC, HFONT,
    PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN,
};
use windows_sys::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
    LoadCursorW, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor,
    SetForegroundWindow, SetTimer, ShowWindow, SystemParametersInfoW, TranslateMessage,
    CS_DROPSHADOW, HTCAPTION, HTCLIENT, IDC_ARROW, IDC_HAND, MSG, SPI_GETWORKAREA, SW_MINIMIZE,
    SW_SHOW, WM_APP, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};

const SPLASH: &[u8] =
    include_bytes!("../../../game/data/Assets-SD/Splash/FC-SplashBackground@2x.png");
const LOGO: &[u8] = include_bytes!("../../../game/data/Assets-SD/Splash/Fruit-Craft-F@2x.png");

const W: i32 = 880;
const H: i32 = 560;
const LEFT_W: i32 = 300;
const X0: i32 = 340;
const CW: i32 = 500;

const BG: u32 = 0x0D1020;
const PANEL: u32 = 0x0A0C19;
const CARD: u32 = 0x141A30;
const BORDER: u32 = 0x232A45;
const TEXT: u32 = 0xF3F4F7;
const MUTED: u32 = 0x8A93AD;
const DIM: u32 = 0x5B6380;
/// ZHUFYER PLAY green (brand kit: #0A0C19 + #16C45F).
const ACCENT: u32 = 0x16C45F;
const ACCENT_TOP: u32 = 0x2FDA78;
const ACCENT_BOTTOM: u32 = 0x0FA94F;
/// Text on the green buttons and tags.
const ON_GREEN: u32 = 0x0A0C19;
const DEV_BLUE: u32 = 0x38BDF8;
const PLAY_TITLE: &[u8] = include_bytes!("../res/brand/zhufyer-play-title.png");

const WM_DONE: u32 = WM_APP + 1;
const WM_KEY: u32 = WM_APP + 2;
const TIMER_PROGRESS: usize = 1;

const CLOSE: Rect = Rect::new(W - 48, 0, 48, 40);
const MINIMIZE: Rect = Rect::new(W - 96, 0, 48, 40);
const TITLE: Rect = Rect::new(X0, 0, W - 96 - 12 - X0, 44);
const TAG: Rect = Rect::new(X0, 66, CW, 22);
const HEAD: Rect = Rect::new(X0, 90, CW, 54);
const DESC: Rect = Rect::new(X0, 148, CW, 72);
const PRIMARY: Rect = Rect::new(X0 + CW - 140, 488, 140, 48);
const SECONDARY: Rect = Rect::new(X0 + CW - 140 - 12 - 140, 488, 140, 48);
const FOOTNOTE: Rect = Rect::new(X0, 488, CW - 2 * 140 - 24, 48);
const FOLDER_LABEL: Rect = Rect::new(X0, 196, CW, 24);
const FOLDER_BOX: Rect = Rect::new(X0 + 122, 224, CW - 122, 44);
const CHANGE: Rect = Rect::new(X0, 224, 110, 44);
const CHECK_DESKTOP: Rect = Rect::new(X0, 286, CW, 36);
const CHECK_START: Rect = Rect::new(X0, 326, CW, 36);
const SPACE_NOTE: Rect = Rect::new(X0, 376, CW, 60);
const BAR: Rect = Rect::new(X0, 266, CW, 10);
const PERCENT: Rect = Rect::new(X0, 284, CW, 28);
const FILE: Rect = Rect::new(X0, 314, CW, 22);
const CHECK_LAUNCH: Rect = Rect::new(X0, 300, CW, 36);

fn feature(i: usize) -> Rect {
    Rect::new(X0, 236 + i as i32 * 72, CW, 62)
}

fn step(i: usize) -> Rect {
    Rect::new(28, 318 + i as i32 * 40, LEFT_W - 56, 34)
}

fn check_box(row: Rect) -> Rect {
    Rect::new(row.right() - 22, row.y + (row.h - 22) / 2, 22, 22)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Close,
    Minimize,
    Primary,
    Secondary,
    Change,
    Desktop,
    StartMenu,
    Launch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Page {
    Welcome,
    Options,
    Installing,
    Finish,
    Error(String),
    UninstallConfirm,
    Uninstalling,
    UninstallDone,
    UninstallError(String),
}

impl Page {
    fn step(&self) -> usize {
        match self {
            Page::Welcome | Page::UninstallConfirm => 0,
            Page::Options => 1,
            Page::Installing | Page::Uninstalling | Page::Error(_) | Page::UninstallError(_) => 2,
            Page::Finish | Page::UninstallDone => 3,
        }
    }
    fn busy(&self) -> bool {
        matches!(self, Page::Installing | Page::Uninstalling)
    }
}

struct Fonts {
    head: HFONT,
    title: HFONT,
    body: HFONT,
    small: HFONT,
    tag: HFONT,
    button: HFONT,
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [
            self.head,
            self.title,
            self.body,
            self.small,
            self.tag,
            self.button,
        ] {
            gdi::delete_font(f);
        }
    }
}

struct Ui {
    hwnd: HWND,
    page: Page,
    uninstall: bool,
    package: Option<Arc<Package>>,
    opts: Options,
    launch_after: bool,
    progress: Arc<Progress>,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    tracking: bool,
    left: Image,
    frame: Image,
    canvas: Option<Canvas>,
    fonts: Fonts,
    /// Folder to remove the uninstaller from once the window closes.
    finish_dir: Option<PathBuf>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|c| match c.try_borrow_mut() {
        Ok(mut g) => g.as_mut().map(f),
        Err(_) => None,
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn build_left() -> Image {
    let mut img = Image::new(LEFT_W, H, 0xFF00_0000 | PANEL);
    if let Ok(splash) = art::load_png_bytes(SPLASH) {
        // the right half of the splash art: the fruit heroes
        let half = Image {
            w: splash.w / 2,
            h: splash.h,
            px: (0..splash.h)
                .flat_map(|y| {
                    let row = (y * splash.w + splash.w / 2) as usize;
                    splash.px[row..row + (splash.w / 2) as usize].to_vec()
                })
                .collect(),
        };
        img = art::cover(&half, LEFT_W, H);
        art::darken(&mut img, 15);
    }
    let full = Rect::new(0, 0, LEFT_W, H);
    art::gradient_v(
        &mut img,
        Rect::new(0, 0, LEFT_W, 160),
        (PANEL, 200),
        (PANEL, 0),
    );
    art::gradient_v(
        &mut img,
        Rect::new(0, 200, LEFT_W, H - 200),
        (PANEL, 0),
        (PANEL, 245),
    );
    art::gradient_h(&mut img, full, (PANEL, 0), (PANEL, 90));
    if let Ok(logo) = art::load_png_bytes(LOGO) {
        let l = art::fit_into(&logo, 236, 66);
        art::draw_over(&mut img, &l, (LEFT_W - l.w) / 2, 40);
    }
    // publisher: ZHUFYER PLAY title above the footer, a green angled accent on top
    art::fill_parallelogram(
        &mut img,
        Rect::new(LEFT_W - 28 - 120, 0, 120, 4),
        4,
        ACCENT,
        255,
    );
    if let Ok(t) = art::load_png_bytes(PLAY_TITLE) {
        let t = art::fit_into(&t, 170, 32);
        art::draw_over(&mut img, &t, LEFT_W - 28 - t.w, H - 86);
    }
    img
}

pub fn run(a: &Args) -> i32 {
    // SAFETY: COM for the folder picker, on this (UI) thread.
    unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    let n = gdi::load_embedded_fonts();
    let ok = n > 0;
    let fonts = Fonts {
        head: gdi::font(36, 800, ok),
        title: gdi::font(16, 700, ok),
        body: gdi::font(15, 400, ok),
        small: gdi::font(13, 400, ok),
        tag: gdi::make_font("Segoe UI", 13, 700),
        button: gdi::font(16, 700, ok),
    };
    let package = match install::Package::open_self() {
        Ok(p) => p.map(Arc::new),
        Err(_) => None,
    };
    let uninstall = a.uninstall || package.is_none();
    let dir = a
        .dir
        .clone()
        .or_else(|| {
            if uninstall {
                let here = std::env::current_exe().ok()?.parent()?.to_path_buf();
                if here.join(install::MANIFEST).is_file() {
                    return Some(here);
                }
            }
            winsys::installed_dir()
        })
        .unwrap_or_else(install::default_dir);
    let page = if uninstall {
        if dir.join(install::MANIFEST).is_file() {
            Page::UninstallConfirm
        } else if a.uninstall {
            Page::UninstallError(format!("{} {}", strings::NOT_INSTALLED, dir.display()))
        } else {
            Page::Error(strings::NO_PACKAGE.into())
        }
    } else {
        match a.page.as_deref() {
            Some("options") => Page::Options,
            Some("finish") => Page::Finish,
            _ => Page::Welcome,
        }
    };
    let Some(hwnd) = create_window(if uninstall {
        strings::UNINSTALL_WINDOW_TITLE
    } else {
        strings::WINDOW_TITLE
    }) else {
        return 1;
    };
    UI.with(|c| {
        *c.borrow_mut() = Some(Ui {
            hwnd,
            page,
            uninstall,
            package,
            opts: Options {
                dir,
                desktop: a.desktop,
                start_menu: a.start_menu,
            },
            launch_after: true,
            progress: Arc::new(Progress::default()),
            hover: None,
            pressed: None,
            tracking: false,
            left: build_left(),
            frame: Image::new(W, H, 0xFF00_0000 | BG),
            canvas: None,
            fonts,
            finish_dir: None,
        })
    });
    // SAFETY: our window.
    unsafe {
        let pref = 2u32;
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
    // SAFETY: standard message loop.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let r = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if r == 0 || r == -1 {
            break;
        }
        if msg.message == WM_KEYDOWN {
            let k = msg.wParam as u16;
            if k == VK_RETURN || k == VK_ESCAPE {
                unsafe { PostMessageW(hwnd, WM_KEY, k as WPARAM, 0) };
                continue;
            }
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let finish = UI.with(|c| c.borrow_mut().take().and_then(|u| u.finish_dir));
    if let Some(dir) = finish {
        winsys::finish_uninstall(&dir);
    }
    0
}

fn create_window(title: &str) -> Option<HWND> {
    // SAFETY: class registration and window creation with live strings.
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class = wide("FruitcraftPcSetup");
        let icon = LoadIconW(hinst, 1 as *const u16);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DROPSHADOW,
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
            return None;
        }
        let mut area = windows_sys::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as *mut _, 0);
        let x = area.left + ((area.right - area.left) - W).max(0) / 2;
        let y = area.top + ((area.bottom - area.top) - H).max(0) / 2;
        let t = wide(title);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            t.as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            x,
            y,
            W,
            H,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        (!hwnd.is_null()).then_some(hwnd)
    }
}

fn pick_folder(owner: HWND) -> Option<PathBuf> {
    let title = wide(strings::FOLDER);
    // SAFETY: zeroed POD; the returned PIDL is freed with CoTaskMemFree.
    unsafe {
        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.hwndOwner = owner;
        bi.lpszTitle = title.as_ptr();
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0;
        CoTaskMemFree(pidl as *const _);
        if !ok {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
    }
}

impl Ui {
    fn invalidate(&self) {
        // SAFETY: our window.
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
    }

    fn hits(&self) -> Vec<(Hit, Rect)> {
        let mut v = vec![(Hit::Close, CLOSE), (Hit::Minimize, MINIMIZE)];
        match self.page {
            Page::Welcome => {
                v.push((Hit::Primary, PRIMARY));
                v.push((Hit::Secondary, SECONDARY));
            }
            Page::Options => {
                v.push((Hit::Primary, PRIMARY));
                v.push((Hit::Secondary, SECONDARY));
                v.push((Hit::Change, CHANGE));
                v.push((Hit::Desktop, CHECK_DESKTOP));
                v.push((Hit::StartMenu, CHECK_START));
            }
            Page::Finish => {
                v.push((Hit::Primary, PRIMARY));
                v.push((Hit::Launch, CHECK_LAUNCH));
            }
            Page::Error(_) => {
                v.push((Hit::Primary, PRIMARY));
                if self.package.is_some() {
                    v.push((Hit::Secondary, SECONDARY));
                }
            }
            Page::UninstallConfirm => {
                v.push((Hit::Primary, PRIMARY));
                v.push((Hit::Secondary, SECONDARY));
            }
            Page::UninstallDone | Page::UninstallError(_) => v.push((Hit::Primary, PRIMARY)),
            Page::Installing | Page::Uninstalling => {}
        }
        v
    }

    fn hit_at(&self, x: i32, y: i32) -> Option<Hit> {
        self.hits()
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(h, _)| h)
    }

    fn compose(&mut self) {
        let hits = self.hits();
        let hover = self.hover;
        let pressed = self.pressed;
        let page = self.page.clone();
        let (desktop, start_menu, launch_after) =
            (self.opts.desktop, self.opts.start_menu, self.launch_after);
        let permille = self.progress.permille.load(Ordering::Relaxed) as i32;
        let f = &mut self.frame;
        f.px.fill(0xFF00_0000 | BG);
        art::blit(f, &self.left, 0, 0);
        art::fill_rect(f, Rect::new(LEFT_W, 0, 1, H), BORDER, 255);
        for (h, r, c) in [
            (Hit::Close, CLOSE, 0xC4283C),
            (Hit::Minimize, MINIMIZE, 0x262A33),
        ] {
            if hover == Some(h) {
                art::fill_rect(f, r, c, 255);
            }
        }
        let cur = page.step();
        for i in 0..4 {
            let s = step(i);
            let dot = Rect::new(s.right() - 30, s.y + 5, 30, 24);
            if i == cur {
                art::fill_parallelogram(f, dot, 7, ACCENT, 255);
            } else if i < cur {
                art::fill_parallelogram(f, dot, 7, 0x0C3A24, 255);
            } else {
                art::fill_parallelogram(f, dot, 7, 0x1A2038, 255);
            }
        }
        let hot = |h: Hit| hover == Some(h) || pressed == Some(h);
        let has = |h: Hit| hits.iter().any(|(x, _)| *x == h);
        if page == Page::Welcome {
            for i in 0..3 {
                let r = feature(i);
                art::fill_round_rect(f, r, 12, CARD, 255);
                art::stroke_round_rect(f, r, 12, 1, BORDER, 255);
                let dot = Rect::new(r.right() - 26, r.y + 17, 8, 8);
                art::fill_round_rect(f, dot, 4, if i == 2 { DEV_BLUE } else { ACCENT }, 255);
            }
        }
        if page == Page::Options {
            art::fill_round_rect(f, FOLDER_BOX, 10, CARD, 255);
            art::stroke_round_rect(f, FOLDER_BOX, 10, 1, BORDER, 255);
        }
        for (h, row, on) in [
            (Hit::Desktop, CHECK_DESKTOP, desktop),
            (Hit::StartMenu, CHECK_START, start_menu),
            (Hit::Launch, CHECK_LAUNCH, launch_after),
        ] {
            if has(h) {
                let b = check_box(row);
                if on {
                    art::fill_round_rect_v(f, b, 6, ACCENT_TOP, ACCENT_BOTTOM, 255);
                } else {
                    art::fill_round_rect(f, b, 6, if hot(h) { 0x2A2E37 } else { CARD }, 255);
                    art::stroke_round_rect(f, b, 6, 1, 0x5A606C, 255);
                }
            }
        }
        if matches!(page, Page::Installing | Page::Uninstalling) {
            let p = permille;
            art::fill_round_rect(f, BAR, 5, 0x262A33, 255);
            let w = (BAR.w * p / 1000).max(10);
            // right-to-left progress
            art::fill_round_rect_v(
                f,
                Rect::new(BAR.right() - w, BAR.y, w, BAR.h),
                5,
                ACCENT_TOP,
                ACCENT_BOTTOM,
                255,
            );
        }
        if has(Hit::Change) {
            let r = CHANGE;
            art::fill_parallelogram(
                f,
                r,
                10,
                if hot(Hit::Change) { 0x2A3356 } else { 0x1A2038 },
                255,
            );
        }
        if has(Hit::Secondary) {
            let r = SECONDARY;
            let h = hot(Hit::Secondary);
            art::fill_parallelogram(f, r, 10, if h { 0x2A3356 } else { 0x1A2038 }, 255);
            art::fill_parallelogram(
                f,
                Rect::new(r.x, r.bottom() - 2, r.w - 2, 2),
                2,
                if h { ACCENT } else { BORDER },
                255,
            );
        }
        if has(Hit::Primary) {
            let r = PRIMARY;
            let (t, b) = if hot(Hit::Primary) {
                (0x45E58A, ACCENT)
            } else {
                (ACCENT_TOP, ACCENT_BOTTOM)
            };
            art::fill_parallelogram_v(f, r, 10, t, b, 255);
        }
    }

    fn texts(&self, dc: HDC) {
        let f = &self.fonts;
        gdi::text(
            dc,
            f.title,
            "×",
            CLOSE,
            if self.hover == Some(Hit::Close) {
                TEXT
            } else {
                MUTED
            },
            DT_CENTER,
        );
        gdi::text(dc, f.title, "—", MINIMIZE, MUTED, DT_CENTER);
        let title = if self.uninstall {
            strings::UNINSTALL_WINDOW_TITLE
        } else {
            strings::WINDOW_TITLE
        };
        gdi::text(dc, f.small, title, TITLE, MUTED, DT_RIGHT);
        let cur = self.page.step();
        for (i, label) in strings::STEPS.iter().enumerate() {
            let s = step(i);
            let dot = Rect::new(s.right() - 30, s.y + 5, 30, 24);
            let num = strings::persian_digits(i as u64 + 1);
            let c = if i == cur { ON_GREEN } else { 0xB8BEC9 };
            gdi::text(dc, f.small, &num, dot, c, DT_CENTER);
            let lc = if i == cur {
                TEXT
            } else if i < cur {
                0xC9CED8
            } else {
                0x8A909C
            };
            let lf = if i == cur { f.title } else { f.body };
            gdi::text(
                dc,
                lf,
                label,
                Rect::new(s.x, s.y, s.w - 36, s.h),
                lc,
                DT_RIGHT,
            );
        }
        gdi::text(
            dc,
            f.small,
            &format!("{} · {}", strings::BRAND_FOOT, env!("CARGO_PKG_VERSION")),
            Rect::new(28, H - 44, LEFT_W - 56, 24),
            DIM,
            DT_RIGHT,
        );
        gdi::text(
            dc,
            f.tag,
            &strings::tag(env!("CARGO_PKG_VERSION")),
            TAG,
            ACCENT,
            DT_RIGHT,
        );

        let button = |r: Rect, s: &str, c: u32| gdi::text(dc, f.button, s, r, c, DT_CENTER);
        match &self.page {
            Page::Welcome => {
                gdi::text(dc, f.head, strings::WELCOME_TITLE, HEAD, TEXT, DT_RIGHT);
                gdi::paragraph(dc, f.body, strings::WELCOME_TEXT, DESC, MUTED, DT_RIGHT);
                for (i, (t, s)) in strings::FEATURES.iter().enumerate() {
                    let r = feature(i);
                    gdi::text(
                        dc,
                        f.title,
                        t,
                        Rect::new(r.x + 16, r.y + 6, r.w - 16 - 40, 26),
                        TEXT,
                        DT_RIGHT,
                    );
                    gdi::text(
                        dc,
                        f.small,
                        s,
                        Rect::new(r.x + 16, r.y + 32, r.w - 16 - 40, 22),
                        MUTED,
                        DT_RIGHT,
                    );
                }
                gdi::paragraph(dc, f.small, strings::FOOTNOTE, FOOTNOTE, DIM, DT_RIGHT);
                button(PRIMARY, strings::BTN_INSTALL, ON_GREEN);
                button(SECONDARY, strings::BTN_OPTIONS, TEXT);
            }
            Page::Options => {
                gdi::text(dc, f.head, strings::OPTIONS_TITLE, HEAD, TEXT, DT_RIGHT);
                gdi::paragraph(dc, f.body, strings::OPTIONS_TEXT, DESC, MUTED, DT_RIGHT);
                gdi::text(
                    dc,
                    f.title,
                    strings::FOLDER,
                    FOLDER_LABEL,
                    0xC9CED8,
                    DT_RIGHT,
                );
                gdi::path_text(
                    dc,
                    f.small,
                    &self.opts.dir.display().to_string(),
                    FOLDER_BOX.inset(12),
                    TEXT,
                    DT_LEFT,
                );
                button(CHANGE, strings::BTN_CHANGE, TEXT);
                for (row, label) in [
                    (CHECK_DESKTOP, strings::DESKTOP),
                    (CHECK_START, strings::START_MENU),
                ] {
                    gdi::text(
                        dc,
                        f.body,
                        label,
                        Rect::new(row.x, row.y, row.w - 36, row.h),
                        TEXT,
                        DT_RIGHT,
                    );
                }
                let mb = self
                    .package
                    .as_ref()
                    .map(|p| p.total_size() / (1024 * 1024))
                    .unwrap_or(0);
                gdi::paragraph(
                    dc,
                    f.small,
                    &strings::space_note(mb),
                    SPACE_NOTE,
                    MUTED,
                    DT_RIGHT,
                );
                button(PRIMARY, strings::BTN_INSTALL, ON_GREEN);
                button(SECONDARY, strings::BTN_BACK, TEXT);
            }
            Page::Installing | Page::Uninstalling => {
                let (t, d) = if self.page == Page::Installing {
                    (strings::INSTALLING_TITLE, strings::INSTALLING_TEXT)
                } else {
                    (strings::UNINSTALLING_TITLE, strings::UNINSTALL_TEXT)
                };
                gdi::text(dc, f.head, t, HEAD, TEXT, DT_RIGHT);
                gdi::paragraph(dc, f.body, d, DESC, MUTED, DT_RIGHT);
                let p = self.progress.permille.load(Ordering::Relaxed);
                gdi::text(dc, f.title, &strings::percent(p), PERCENT, TEXT, DT_RIGHT);
                let file = self
                    .progress
                    .file
                    .lock()
                    .map(|s| s.clone())
                    .unwrap_or_default();
                gdi::path_text(dc, f.small, &file, FILE, DIM, DT_LEFT);
            }
            Page::Finish => {
                gdi::text(dc, f.head, strings::FINISH_TITLE, HEAD, TEXT, DT_RIGHT);
                gdi::paragraph(
                    dc,
                    f.body,
                    &strings::finish_text(&self.opts.dir.display().to_string()),
                    Rect::new(X0, DESC.y, CW, 110),
                    MUTED,
                    DT_RIGHT,
                );
                let row = CHECK_LAUNCH;
                gdi::text(
                    dc,
                    f.body,
                    strings::LAUNCH_NOW,
                    Rect::new(row.x, row.y, row.w - 36, row.h),
                    TEXT,
                    DT_RIGHT,
                );
                button(PRIMARY, strings::BTN_FINISH, ON_GREEN);
            }
            Page::Error(e) | Page::UninstallError(e) => {
                let t = if matches!(self.page, Page::Error(_)) {
                    strings::ERROR_TITLE
                } else {
                    strings::UNINSTALL_FAILED_TITLE
                };
                gdi::text(dc, f.head, t, HEAD, TEXT, DT_RIGHT);
                gdi::paragraph(
                    dc,
                    f.body,
                    e,
                    Rect::new(X0, DESC.y, CW, 220),
                    0xFF9AA6,
                    DT_RIGHT,
                );
                button(PRIMARY, strings::BTN_CLOSE, ON_GREEN);
                if self.package.is_some() && matches!(self.page, Page::Error(_)) {
                    button(SECONDARY, strings::BTN_BACK, TEXT);
                }
            }
            Page::UninstallConfirm => {
                gdi::text(dc, f.head, strings::UNINSTALL_TITLE, HEAD, TEXT, DT_RIGHT);
                gdi::paragraph(
                    dc,
                    f.body,
                    strings::UNINSTALL_TEXT,
                    Rect::new(X0, DESC.y, CW, 90),
                    MUTED,
                    DT_RIGHT,
                );
                gdi::path_text(
                    dc,
                    f.small,
                    &self.opts.dir.display().to_string(),
                    Rect::new(X0, 250, CW, 24),
                    TEXT,
                    DT_LEFT,
                );
                button(PRIMARY, strings::BTN_REMOVE, ON_GREEN);
                button(SECONDARY, strings::BTN_CANCEL, TEXT);
            }
            Page::UninstallDone => {
                gdi::text(
                    dc,
                    f.head,
                    strings::UNINSTALL_DONE_TITLE,
                    HEAD,
                    TEXT,
                    DT_RIGHT,
                );
                gdi::paragraph(
                    dc,
                    f.body,
                    strings::UNINSTALL_DONE_TEXT,
                    DESC,
                    MUTED,
                    DT_RIGHT,
                );
                button(PRIMARY, strings::BTN_CLOSE, ON_GREEN);
            }
        }
    }

    fn paint(&mut self) {
        // SAFETY: BeginPaint/EndPaint pair; the canvas is ours.
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            if hdc.is_null() {
                return;
            }
            if self.canvas.is_none() {
                self.canvas = Canvas::new(hdc, W, H);
            }
            self.compose();
            if let Some(c) = self.canvas.as_mut() {
                c.put(&self.frame);
                let dc = c.dc;
                self.texts(dc);
                BitBlt(hdc, 0, 0, W, H, dc, 0, 0, SRCCOPY);
            }
            EndPaint(self.hwnd, &ps);
        }
    }

    fn start_install(&mut self) {
        let Some(pkg) = self.package.clone() else {
            self.page = Page::Error(strings::NO_PACKAGE.into());
            return;
        };
        self.page = Page::Installing;
        self.progress = Arc::new(Progress::default());
        let progress = self.progress.clone();
        let opts = self.opts.clone();
        let hwnd = self.hwnd as isize;
        // SAFETY: our window; the timer only repaints.
        unsafe { SetTimer(self.hwnd, TIMER_PROGRESS, 120, None) };
        std::thread::spawn(move || {
            let r = install::install(&pkg, &opts, &progress).map_err(|e| e.to_string());
            post(hwnd as HWND, Box::new(r));
        });
    }

    fn start_uninstall(&mut self) {
        self.page = Page::Uninstalling;
        self.progress = Arc::new(Progress::default());
        let progress = self.progress.clone();
        let dir = self.opts.dir.clone();
        let hwnd = self.hwnd as isize;
        // SAFETY: our window.
        unsafe { SetTimer(self.hwnd, TIMER_PROGRESS, 120, None) };
        std::thread::spawn(move || {
            let r = install::uninstall(&dir, false, &progress).map_err(|e| e.to_string());
            post(hwnd as HWND, Box::new(r));
        });
    }

    fn on_done(&mut self, r: Result<(), String>) {
        // SAFETY: our timer.
        unsafe { KillTimer(self.hwnd, TIMER_PROGRESS) };
        self.page = match (self.page.clone(), r) {
            (Page::Installing, Ok(())) => Page::Finish,
            (Page::Installing, Err(e)) => Page::Error(e),
            (_, Ok(())) => {
                self.finish_dir = Some(self.opts.dir.clone());
                Page::UninstallDone
            }
            (_, Err(e)) => Page::UninstallError(e),
        };
        self.invalidate();
    }

    /// Returns true when the window should close.
    fn action(&mut self, h: Hit) -> bool {
        match h {
            Hit::Close => return !self.page.busy(),
            Hit::Minimize => {
                // SAFETY: our window.
                unsafe { ShowWindow(self.hwnd, SW_MINIMIZE) };
            }
            Hit::Primary => match self.page {
                Page::Welcome | Page::Options => self.start_install(),
                Page::Finish => {
                    if self.launch_after {
                        let _ = winsys::launch(&self.opts.dir);
                    }
                    return true;
                }
                Page::UninstallConfirm => self.start_uninstall(),
                Page::Error(_) | Page::UninstallDone | Page::UninstallError(_) => return true,
                Page::Installing | Page::Uninstalling => {}
            },
            Hit::Secondary => match self.page {
                Page::Welcome => self.page = Page::Options,
                Page::Options | Page::Error(_) => self.page = Page::Welcome,
                Page::UninstallConfirm => return true,
                _ => {}
            },
            Hit::Change => {
                if let Some(p) = pick_folder(self.hwnd) {
                    self.opts.dir = install::with_app_folder(&p);
                }
            }
            Hit::Desktop => self.opts.desktop = !self.opts.desktop,
            Hit::StartMenu => self.opts.start_menu = !self.opts.start_menu,
            Hit::Launch => self.launch_after = !self.launch_after,
        }
        self.invalidate();
        false
    }
}

fn post(hwnd: HWND, r: Box<Result<(), String>>) {
    let p = Box::into_raw(r);
    // SAFETY: the window takes ownership in WM_DONE.
    if unsafe { PostMessageW(hwnd, WM_DONE, 0, p as LPARAM) } == 0 {
        drop(unsafe { Box::from_raw(p) });
    }
}

fn xy(l: LPARAM) -> (i32, i32) {
    (
        (l & 0xFFFF) as i16 as i32,
        ((l >> 16) & 0xFFFF) as i16 as i32,
    )
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut close = false;
    let r: Option<LRESULT> = match msg {
        WM_PAINT => with_ui(|u| {
            u.paint();
            0
        }),
        WM_ERASEBKGND => Some(1),
        WM_NCHITTEST => {
            let (sx, sy) = xy(lparam);
            let mut pt = POINT { x: sx, y: sy };
            // SAFETY: our window.
            unsafe { ScreenToClient(hwnd, &mut pt) };
            with_ui(|u| {
                if pt.y < 44 && u.hit_at(pt.x, pt.y).is_none() || (pt.x < LEFT_W && pt.y < 140) {
                    HTCAPTION as LRESULT
                } else {
                    HTCLIENT as LRESULT
                }
            })
        }
        WM_MOUSEMOVE => with_ui(|u| {
            if !u.tracking {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: valid struct.
                u.tracking = unsafe { TrackMouseEvent(&mut t) } != 0;
            }
            let (x, y) = xy(lparam);
            let h = u.hit_at(x, y);
            if h != u.hover {
                u.hover = h;
                u.invalidate();
            }
            0
        }),
        0x02A3 /* WM_MOUSELEAVE */ => with_ui(|u| {
            u.tracking = false;
            u.hover = None;
            u.invalidate();
            0
        }),
        WM_SETCURSOR => with_ui(|u| u.hover.is_some()).and_then(|hand| {
            hand.then(|| {
                // SAFETY: system cursor.
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
                1
            })
        }),
        WM_LBUTTONDOWN => with_ui(|u| {
            let (x, y) = xy(lparam);
            u.pressed = u.hit_at(x, y);
            // SAFETY: our window.
            unsafe { SetCapture(hwnd) };
            u.invalidate();
            0
        }),
        WM_LBUTTONUP => with_ui(|u| {
            let (x, y) = xy(lparam);
            let h = u.hit_at(x, y);
            let p = u.pressed.take();
            // SAFETY: our capture.
            unsafe { ReleaseCapture() };
            if let Some(h) = h.filter(|h| Some(*h) == p) {
                close = u.action(h);
            }
            u.invalidate();
            0
        }),
        WM_KEY => with_ui(|u| {
            let k = wparam as u16;
            if k == VK_RETURN && u.hits().iter().any(|(h, _)| *h == Hit::Primary) {
                close = u.action(Hit::Primary);
            } else if k == VK_ESCAPE && !u.page.busy() {
                close = true;
            }
            0
        }),
        WM_TIMER => with_ui(|u| {
            u.invalidate();
            0
        }),
        WM_DONE => {
            // SAFETY: posted by `post`.
            let res = unsafe { Box::from_raw(lparam as *mut Result<(), String>) };
            with_ui(|u| {
                u.on_done(*res);
                0
            })
        }
        WM_CLOSE => with_ui(|u| {
            close = !u.page.busy();
            0
        }),
        WM_DESTROY => {
            // SAFETY: ends the loop.
            unsafe { PostQuitMessage(0) };
            Some(0)
        }
        _ => None,
    };
    if close {
        // SAFETY: our window.
        unsafe { DestroyWindow(hwnd) };
    }
    match r {
        Some(v) => v,
        // SAFETY: default processing.
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
