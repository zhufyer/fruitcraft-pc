//! The debug workbench (debug mode only): one window, three columns.
//!
//! * LEFT: the Lua console — built-in help, history (Up / Down, kept in
//!   `fruitcraft-console-history.txt`), Tab completion, eval in the local
//!   game process (off until debug.config `lua_console = 1` or its button).
//! * CENTER: the game itself. The engine's window is re-parented into the
//!   column as a child window (aspect ratio kept). When Windows refuses that,
//!   the game window is docked over the column instead, exactly aligned, and
//!   the header says so.
//! * RIGHT: the inspector — live requests (time / type / method / endpoint /
//!   status / duration with colour badges, pretty JSON detail, copy), tables
//!   (profile snapshot, the game's `Data.*` catalogs and player models;
//!   sortable, filterable, with the game's own pictures) and tools.
//!
//! It talks to the bootstrap over the loopback bridge (`bridge.rs`). Server
//! side it is read-only: it only repeats the game's own read requests.
use super::bridge::Bridge;
use super::shell;
use super::wide::wide;
use crate::art::{self, Image};
use crate::devbridge::{self, DetailView, History, ReqWord, Requests, Table};
use crate::geom::Rect;
use crate::json::{self, Value};
use crate::{debugcfg, logf};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection,
    CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HBITMAP, HDC, HFONT, HGDIOBJ, PAINTSTRUCT, PS_SOLID,
    SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::Graphics::Gdi::{BitBlt, GetDC, GetTextExtentPoint32W, ReleaseDC};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    ImageList_Add, ImageList_Create, ImageList_Destroy, InitCommonControlsEx, SetWindowTheme,
    DRAWITEMSTRUCT, HIMAGELIST, ICC_LISTVIEW_CLASSES, ILC_COLOR32, INITCOMMONCONTROLSEX, LVCOLUMNW,
    NMLISTVIEW, NMLVCUSTOMDRAW, NMLVDISPINFOW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetParent,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IsWindow, KillTimer,
    LoadCursorW, LoadIconW, MoveWindow, PostMessageW, RegisterClassExW, SendMessageW, SetParent,
    SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, BS_OWNERDRAW,
    CBS_DROPDOWNLIST, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, ES_WANTRETURN,
    GWLP_HWNDPARENT, GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, IDC_ARROW, LBS_NOINTEGRALHEIGHT,
    LBS_NOTIFY, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOW, SW_SHOWMAXIMIZED, WM_APP, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT,
    WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN,
    WM_MOVE, WM_NOTIFY, WM_PAINT, WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_WINDOWEDGE, WS_HSCROLL,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
    WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

pub const CLASS_NAME: &str = "FruitcraftDebugWorkbench";
const HOST_CLASS: &str = "FruitcraftGameHost";
const TITLE: &str = "Fruitcraft · Debug workbench";

/// A bridge line (`Box<String>` in LPARAM; WPARAM 1 connected, 2 closed).
pub const WM_BRIDGE: u32 = WM_APP + 40;
/// The engine's window was found (WPARAM = its HWND).
pub const WM_GAME_WINDOW: u32 = WM_APP + 41;
const WM_COMPLETE: u32 = WM_APP + 43;
const WM_HISTORY: u32 = WM_APP + 44;
const WM_COMPLETE_MOVE: u32 = WM_APP + 45;
const WM_COMPLETE_ACCEPT: u32 = WM_APP + 46;
const WM_COMPLETE_HIDE: u32 = WM_APP + 47;
const TIMER_TICK: usize = 9;

// control ids (stable: tests/windows/smoke.ps1 drives them)
pub const ID_OUTPUT: usize = 1001;
pub const ID_INPUT: usize = 1002;
pub const ID_RUN: usize = 1003;
pub const ID_HELP: usize = 1004;
pub const ID_CLEAR: usize = 1005;
pub const ID_EVALON: usize = 1006;
pub const ID_COMPLETIONS: usize = 1007;
pub const ID_TAB_REQ: usize = 1101;
pub const ID_TAB_TABLE: usize = 1102;
pub const ID_TAB_TOOLS: usize = 1103;
pub const ID_REQ_FILTER: usize = 1201;
pub const ID_REQ_LIST: usize = 1202;
pub const ID_REQ_DETAIL: usize = 1203;
pub const ID_REQ_COPY: usize = 1204;
pub const ID_REQ_REPEAT: usize = 1205;
pub const ID_REQ_PLAIN: usize = 1206;
pub const ID_REQ_RAW: usize = 1207;
pub const ID_REQ_REVEAL: usize = 1208;
pub const ID_TBL_SOURCE: usize = 1301;
pub const ID_TBL_FILTER: usize = 1302;
pub const ID_TBL_LIST: usize = 1303;
pub const ID_TBL_DETAIL: usize = 1304;
pub const ID_TBL_COUNT: usize = 1305;
pub const ID_TBL_COPY: usize = 1306;
pub const ID_T_RESYNC: usize = 1401;
pub const ID_T_FETCH: usize = 1402;
pub const ID_T_JSON: usize = 1403;
pub const ID_T_CSV: usize = 1404;
pub const ID_T_CLEAR: usize = 1405;
pub const ID_T_FOLDER: usize = 1406;
pub const ID_T_SCENES: usize = 1407;
pub const ID_T_SCENE_LIST: usize = 1408;
pub const ID_T_STATUS: usize = 1409;
pub const ID_HOST: usize = 1500;

// the launcher's own theme (win/ui.rs)
const BG: u32 = 0x0A0C19;
const PANEL: u32 = 0x0D1020;
const CARD: u32 = 0x121629;
const CARD_HOT: u32 = 0x192039;
const BORDER: u32 = 0x232A45;
const TEXT: u32 = 0xF4F6FB;
const SOFT: u32 = 0xC7CCDA;
const MUTED: u32 = 0x8A93AD;
const DIM: u32 = 0x5B6380;
const GREEN: u32 = 0x16C45F;
const ON_GREEN: u32 = 0x0A0C19;
const DEV_BG: u32 = 0x0B192C;
const DEV_BLUE: u32 = 0x38BDF8;
const GOLD: u32 = 0xF6C64A;
const RED: u32 = 0xE5484D;

const GUTTER: i32 = 14;
const TOP: i32 = 58;
const PAD: i32 = 12;
const HEAD: i32 = 34;
const ICON: i32 = 28;

// common-control messages not worth a feature hunt
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;
const EM_SCROLLCARET: u32 = 0x00B7;
const EM_GETRECT: u32 = 0x00B2;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const EM_SETCUEBANNER: u32 = 0x1501;
const EN_CHANGE: u32 = 0x0300;
const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;
const LB_GETCOUNT: u32 = 0x018B;
const LB_GETTEXT: u32 = 0x0189;
const LB_GETTEXTLEN: u32 = 0x018A;
const LBN_DBLCLK: u32 = 2;
const CB_ADDSTRING: u32 = 0x0143;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const CBN_SELCHANGE: u32 = 1;
const BN_CLICKED: u32 = 0;
const LVM_SETBKCOLOR: u32 = 0x1001;
const LVM_SETIMAGELIST: u32 = 0x1003;
const LVM_DELETECOLUMN: u32 = 0x101C;
const LVM_SETCOLUMNWIDTH: u32 = 0x101E;
const LVM_GETHEADER: u32 = 0x101F;
const LVM_SETTEXTCOLOR: u32 = 0x1024;
const LVM_SETTEXTBKCOLOR: u32 = 0x1026;
const LVM_SETITEMCOUNT: u32 = 0x102F;
const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = 0x1036;
const LVM_INSERTCOLUMNW: u32 = 0x1061;
const LVM_SETITEMSTATE: u32 = 0x102B;
const LVM_ENSUREVISIBLE: u32 = 0x1013;
const LVS_REPORT: u32 = 0x0001;
const LVS_SINGLESEL: u32 = 0x0004;
const LVS_SHOWSELALWAYS: u32 = 0x0008;
const LVS_OWNERDATA: u32 = 0x1000;
const LVS_EX_FULLROWSELECT: usize = 0x20;
const LVS_EX_DOUBLEBUFFER: usize = 0x10000;
const LVSIL_SMALL: usize = 1;
const LVIF_TEXT: u32 = 1;
const LVIF_IMAGE: u32 = 2;
const LVIS_SELECTED: u32 = 2;
const LVIS_FOCUSED: u32 = 1;
const LVCF_FMT: u32 = 1;
const LVCF_WIDTH: u32 = 2;
const LVCF_TEXT: u32 = 4;
const LVN_GETDISPINFOW: u32 = (-177i32) as u32;
const LVN_ITEMCHANGED: u32 = (-101i32) as u32;
const LVN_COLUMNCLICK: u32 = (-108i32) as u32;
const NM_CUSTOMDRAW: u32 = (-12i32) as u32;
const CDDS_PREPAINT: u32 = 1;
const CDDS_ITEMPREPAINT: u32 = 0x10001;
const CDDS_SUBITEM: u32 = 0x20000;
const CDRF_DODEFAULT: isize = 0;
const CDRF_NEWFONT: isize = 2;
const CDRF_NOTIFYITEMDRAW: isize = 0x20;
const CDRF_NOTIFYSUBITEMDRAW: isize = 0x20;
const VK_RETURN: usize = 0x0D;
const VK_TAB: usize = 0x09;
const VK_UP: usize = 0x26;
const VK_DOWN: usize = 0x28;
const VK_ESCAPE: usize = 0x1B;
const ODS_SELECTED: u32 = 1;

/// What the launcher hands the workbench.
pub struct Spec {
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub debug_path: PathBuf,
    pub info_file: PathBuf,
    /// Game content size the center keeps the aspect of.
    pub aspect: (u32, u32),
    pub lua_eval: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Embed {
    Waiting,
    Embedded,
    Docked,
    Ended,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Eval,
    Complete,
    Table,
    Tool(&'static str),
    /// Refresh the source list, then open the default table.
    SourcesThenTable,
    Other,
}

struct Workbench {
    hwnd: HWND,
    host: HWND,
    c: HashMap<usize, HWND>,
    spec_data: PathBuf,
    log_dir: PathBuf,
    debug_path: PathBuf,
    info_file: PathBuf,
    aspect: (u32, u32),
    eval_on: bool,
    bridge: Option<Bridge>,
    connected: bool,
    game: Option<HWND>,
    game_style: isize,
    game_ex: isize,
    embed: Embed,
    scene: String,
    requests: Requests,
    req_view: Vec<usize>,
    req_selected: Option<i64>,
    /// «متن ساده» (decoded, default) or «خام» (raw wire).
    view: DetailView,
    /// Local "show secrets": the game sends the unmasked copy on request.
    reveal: bool,
    reveal_asked: std::collections::HashSet<(i64, bool)>,
    table: Table,
    tbl_view: Vec<usize>,
    sort: Option<(usize, bool)>,
    sources: Vec<String>,
    images: HIMAGELIST,
    image_index: HashMap<String, i32>,
    history: History,
    completions: Vec<String>,
    seq: u64,
    pending: HashMap<u64, Pending>,
    tab: usize,
    tool_status: String,
    fonts: Fonts,
    logged_requests: usize,
}

struct Fonts {
    label: HFONT,
    bold: HFONT,
    title: HFONT,
    mono: HFONT,
    small_mono: HFONT,
}

thread_local! {
    static WB: RefCell<Option<Workbench>> = const { RefCell::new(None) };
    // read while the state may be borrowed (paint / colour messages)
    static BRUSH_PANEL: Cell<isize> = const { Cell::new(0) };
    static BRUSH_BG: Cell<isize> = const { Cell::new(0) };
    static TAB: Cell<usize> = const { Cell::new(0) };
    static EVAL_ON: Cell<bool> = const { Cell::new(false) };
    static RAW_VIEW: Cell<bool> = const { Cell::new(false) };
    static REVEAL: Cell<bool> = const { Cell::new(false) };
    static INPUT_PROC: Cell<isize> = const { Cell::new(0) };
    static HEADER_TEXT: RefCell<(String, String, String)> = const { RefCell::new((String::new(), String::new(), String::new())) };
}

fn with<R>(f: impl FnOnce(&mut Workbench) -> R) -> Option<R> {
    WB.with(|w| match w.try_borrow_mut() {
        Ok(mut g) => g.as_mut().map(f),
        Err(_) => None,
    })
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

fn colorref(rgb: u32) -> u32 {
    super::gdi::colorref(rgb)
}

/// Opens the workbench (or brings it back) and starts the bridge. Returns
/// the window, the bridge port and the token for the game's environment.
pub fn open(spec: Spec) -> Option<(HWND, u16, String)> {
    if let Some(existing) = with(|w| (w.hwnd, w.bridge.as_ref().map(|b| (b.port, b.token.clone()))))
    {
        // a new session in the same workbench: fresh request list
        let (hwnd, b) = existing;
        with(|w| {
            w.eval_on = spec.lua_eval;
            EVAL_ON.with(|c| c.set(w.eval_on));
            w.embed = Embed::Waiting;
            w.game = None;
            w.aspect = spec.aspect;
            w.requests = Requests::default();
            w.req_view.clear();
            w.req_selected = None;
            w.reveal_asked.clear();
            w.logged_requests = 0;
            w.refresh_requests();
            w.set_detail("");
            w.update_header();
            w.layout();
        });
        // SAFETY: our window.
        unsafe { ShowWindow(hwnd, SW_SHOWMAXIMIZED) };
        let (port, token) = b?;
        return Some((hwnd, port, token));
    }
    // SAFETY: class registration and window creation with NUL-terminated
    // strings that outlive the calls.
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES | 0x4000, /* ICC_STANDARD_CLASSES */
        };
        InitCommonControlsEx(&icc);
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
        RegisterClassExW(&wc);
        let host_class = wide(HOST_CLASS);
        let hc = WNDCLASSEXW {
            lpfnWndProc: Some(host_proc),
            lpszClassName: host_class.as_ptr(),
            hIcon: std::ptr::null_mut(),
            hIconSm: std::ptr::null_mut(),
            ..wc
        };
        RegisterClassExW(&hc);
        let area = super::sys::work_area();
        let title = wide(TITLE);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_WINDOWEDGE,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            area.x,
            area.y,
            area.w,
            area.h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            logf!("workbench: CreateWindowExW failed");
            return None;
        }
        let fonts = Fonts {
            label: super::gdi::make_font("Segoe UI", 15, 400),
            bold: super::gdi::make_font("Segoe UI Semibold", 15, 600),
            title: super::gdi::make_font("Segoe UI", 18, 700),
            mono: super::gdi::make_font("Consolas", 15, 400),
            small_mono: super::gdi::make_font("Consolas", 13, 400),
        };
        let mut c: HashMap<usize, HWND> = HashMap::new();
        let mk = |c: &mut HashMap<usize, HWND>,
                  class: &str,
                  text: &str,
                  style: u32,
                  ex: u32,
                  id: usize,
                  font: HFONT| {
            let cl = wide(class);
            let t = wide(text);
            let h = CreateWindowExW(
                ex,
                cl.as_ptr(),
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
            SendMessageW(h, WM_SETFONT, font as WPARAM, 1);
            c.insert(id, h);
            h
        };
        let dark = |h: HWND| {
            let t = wide("DarkMode_Explorer");
            SetWindowTheme(h, t.as_ptr(), std::ptr::null());
        };
        // left: console
        let out = mk(
            &mut c,
            "EDIT",
            "",
            WS_VSCROLL
                | WS_HSCROLL
                | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32,
            0,
            ID_OUTPUT,
            fonts.mono,
        );
        SendMessageW(out, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        dark(out);
        let input = mk(
            &mut c,
            "EDIT",
            "",
            WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
            0,
            ID_INPUT,
            fonts.mono,
        );
        dark(input);
        let prev = SetWindowLongPtrW(input, GWLP_WNDPROC, input_proc as *const () as isize);
        INPUT_PROC.with(|p| p.set(prev));
        for (id, label) in [
            (ID_RUN, "Run ⏎"),
            (ID_HELP, "Help"),
            (ID_CLEAR, "Clear"),
            (ID_EVALON, "Turn Lua eval on"),
        ] {
            mk(
                &mut c,
                "BUTTON",
                label,
                WS_TABSTOP | BS_OWNERDRAW as u32,
                0,
                id,
                fonts.label,
            );
        }
        let comp = mk(
            &mut c,
            "LISTBOX",
            "",
            WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
            0,
            ID_COMPLETIONS,
            fonts.small_mono,
        );
        dark(comp);
        ShowWindow(comp, SW_HIDE);
        // center: the game's host
        let host = {
            let t = wide("");
            CreateWindowExW(
                0,
                host_class.as_ptr(),
                t.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0,
                0,
                10,
                10,
                hwnd,
                ID_HOST as _,
                hinst,
                std::ptr::null(),
            )
        };
        c.insert(ID_HOST, host);
        // right: inspector
        for (id, label) in [
            (ID_TAB_REQ, "Requests"),
            (ID_TAB_TABLE, "Table"),
            (ID_TAB_TOOLS, "Tools"),
        ] {
            mk(
                &mut c,
                "BUTTON",
                label,
                BS_OWNERDRAW as u32,
                0,
                id,
                fonts.bold,
            );
        }
        let f = mk(
            &mut c,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            0,
            ID_REQ_FILTER,
            fonts.label,
        );
        let cue = wide("Filter: url, GET / POST, read / write, status");
        SendMessageW(f, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
        let lv = mk(
            &mut c,
            "SysListView32",
            "",
            WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_OWNERDATA,
            0,
            ID_REQ_LIST,
            fonts.label,
        );
        style_list(lv);
        for (i, (name, w)) in [
            ("# · Time", 122),
            ("Type", 66),
            ("Method", 58),
            ("Endpoint", 150),
            ("Status", 58),
            ("ms", 50),
        ]
        .iter()
        .enumerate()
        {
            insert_column(lv, i, name, *w);
        }
        let det = mk(
            &mut c,
            "EDIT",
            "",
            WS_VSCROLL
                | WS_HSCROLL
                | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32,
            0,
            ID_REQ_DETAIL,
            fonts.small_mono,
        );
        SendMessageW(det, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        dark(det);
        mk(
            &mut c,
            "BUTTON",
            "Copy",
            BS_OWNERDRAW as u32,
            0,
            ID_REQ_COPY,
            fonts.label,
        );
        mk(
            &mut c,
            "BUTTON",
            "Repeat (read only)",
            BS_OWNERDRAW as u32,
            0,
            ID_REQ_REPEAT,
            fonts.label,
        );
        for (id, label) in [
            (ID_REQ_PLAIN, "متن ساده"),
            (ID_REQ_RAW, "خام"),
            (ID_REQ_REVEAL, "Show secrets"),
        ] {
            mk(
                &mut c,
                "BUTTON",
                label,
                WS_TABSTOP | BS_OWNERDRAW as u32,
                0,
                id,
                fonts.label,
            );
        }
        let combo = mk(
            &mut c,
            "COMBOBOX",
            "",
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
            0,
            ID_TBL_SOURCE,
            fonts.label,
        );
        let t = wide("DarkMode_CFD");
        SetWindowTheme(combo, t.as_ptr(), std::ptr::null());
        let tf = mk(
            &mut c,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            0,
            ID_TBL_FILTER,
            fonts.label,
        );
        let cue = wide("Filter rows");
        SendMessageW(tf, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
        mk(
            &mut c,
            "STATIC",
            "",
            0x0002, /* SS_RIGHT */
            0,
            ID_TBL_COUNT,
            fonts.label,
        );
        let tl = mk(
            &mut c,
            "SysListView32",
            "",
            WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_OWNERDATA,
            0,
            ID_TBL_LIST,
            fonts.label,
        );
        style_list(tl);
        let images = ImageList_Create(ICON, ICON, ILC_COLOR32, 64, 64);
        SendMessageW(tl, LVM_SETIMAGELIST, LVSIL_SMALL, images as LPARAM);
        let td = mk(
            &mut c,
            "EDIT",
            "",
            WS_VSCROLL
                | WS_HSCROLL
                | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32,
            0,
            ID_TBL_DETAIL,
            fonts.small_mono,
        );
        dark(td);
        mk(
            &mut c,
            "BUTTON",
            "Copy row",
            BS_OWNERDRAW as u32,
            0,
            ID_TBL_COPY,
            fonts.label,
        );
        for (id, label) in [
            (ID_T_RESYNC, "Re-sync profile snapshot"),
            (ID_T_FETCH, "Fetch fresh data (player/load, read only)"),
            (ID_T_JSON, "Export JSON (requests + table)"),
            (ID_T_CSV, "Export CSV (requests + table)"),
            (ID_T_CLEAR, "Clear cache"),
            (ID_T_FOLDER, "Open save folder"),
            (ID_T_SCENES, "Scene list ↻"),
        ] {
            mk(
                &mut c,
                "BUTTON",
                label,
                BS_OWNERDRAW as u32,
                0,
                id,
                fonts.label,
            );
        }
        mk(&mut c, "STATIC", "", 0, 0, ID_T_STATUS, fonts.label);
        let sl = mk(
            &mut c,
            "LISTBOX",
            "",
            WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
            0,
            ID_T_SCENE_LIST,
            fonts.small_mono,
        );
        dark(sl);

        BRUSH_PANEL.with(|b| b.set(CreateSolidBrush(colorref(PANEL)) as isize));
        BRUSH_BG.with(|b| b.set(CreateSolidBrush(colorref(CARD)) as isize));
        EVAL_ON.with(|e| e.set(spec.lua_eval));

        let bridge = match Bridge::start(hwnd, WM_BRIDGE) {
            Ok(b) => Some(b),
            Err(e) => {
                logf!("workbench: bridge not started: {e}");
                None
            }
        };
        let history = std::fs::read_to_string(spec.log_dir.join("fruitcraft-console-history.txt"))
            .map(|t| History::parse(&t))
            .unwrap_or_default();
        let wb = Workbench {
            hwnd,
            host,
            c,
            spec_data: spec.data_dir,
            log_dir: spec.log_dir,
            debug_path: spec.debug_path,
            info_file: spec.info_file,
            aspect: spec.aspect,
            eval_on: spec.lua_eval,
            bridge,
            connected: false,
            game: None,
            game_style: 0,
            game_ex: 0,
            embed: Embed::Waiting,
            scene: String::new(),
            requests: Requests::default(),
            req_view: Vec::new(),
            req_selected: None,
            view: DetailView::Plain,
            reveal: false,
            reveal_asked: std::collections::HashSet::new(),
            table: Table::default(),
            tbl_view: Vec::new(),
            sort: None,
            sources: Vec::new(),
            images,
            image_index: HashMap::new(),
            history,
            completions: Vec::new(),
            seq: 0,
            pending: HashMap::new(),
            tab: 0,
            tool_status: String::new(),
            fonts,
            logged_requests: 0,
        };
        let port_token = wb.bridge.as_ref().map(|b| (b.port, b.token.clone()));
        WB.with(|w| *w.borrow_mut() = Some(wb));
        with(|w| {
            w.append_output(&format!(
                "Fruitcraft PC debug workbench — Lua {} · type help\r\n",
                if w.eval_on {
                    "eval ON"
                } else {
                    "eval OFF (debug.config lua_console = 0)"
                }
            ));
            w.set_tab(0);
            w.fill_sources();
            w.update_header();
        });
        ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        with(|w| w.layout());
        SetTimer(hwnd, TIMER_TICK, 500, None);
        let (l, m, r) = with(|w| w.columns()).unwrap_or_default();
        logf!(
            "workbench: opened (left {}x{} at {},{}; center {}x{} at {},{}; right {}x{} at {},{}; Lua eval {})",
            l.w, l.h, l.x, l.y, m.w, m.h, m.x, m.y, r.w, r.h, r.x, r.y,
            if spec.lua_eval { "on" } else { "off" }
        );
        let (port, token) = port_token?;
        Some((hwnd, port, token))
    }
}

/// The session ended (the engine exited).
pub fn game_ended() {
    with(|w| {
        w.game = None;
        w.embed = Embed::Ended;
        w.update_header();
        w.append_output("— the game closed —\r\n");
    });
}

/// Closes the workbench (the launcher exits).
pub fn close() {
    if let Some(h) = with(|w| w.hwnd) {
        // SAFETY: our window.
        unsafe { DestroyWindow(h) };
    }
}

unsafe fn style_list(lv: HWND) {
    SendMessageW(
        lv,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER,
        (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as LPARAM,
    );
    SendMessageW(lv, LVM_SETBKCOLOR, 0, colorref(CARD) as LPARAM);
    SendMessageW(lv, LVM_SETTEXTBKCOLOR, 0, colorref(CARD) as LPARAM);
    SendMessageW(lv, LVM_SETTEXTCOLOR, 0, colorref(TEXT) as LPARAM);
    let t = wide("DarkMode_Explorer");
    SetWindowTheme(lv, t.as_ptr(), std::ptr::null());
    let header = SendMessageW(lv, LVM_GETHEADER, 0, 0) as HWND;
    if !header.is_null() {
        let t = wide("DarkMode_ItemsView");
        SetWindowTheme(header, t.as_ptr(), std::ptr::null());
    }
}

unsafe fn insert_column(lv: HWND, i: usize, name: &str, w: i32) {
    let mut t = wide(name);
    let col = LVCOLUMNW {
        mask: LVCF_FMT | LVCF_WIDTH | LVCF_TEXT,
        fmt: 0,
        cx: w,
        pszText: t.as_mut_ptr(),
        cchTextMax: 0,
        iSubItem: i as i32,
        iImage: 0,
        iOrder: 0,
        cxMin: 0,
        cxDefault: 0,
        cxIdeal: 0,
    };
    SendMessageW(lv, LVM_INSERTCOLUMNW, i, &col as *const LVCOLUMNW as LPARAM);
}

fn select_row(lv: HWND, i: usize) {
    // SAFETY: an LVITEMW we own for the call.
    unsafe {
        let mut it: windows_sys::Win32::UI::Controls::LVITEMW = std::mem::zeroed();
        it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        it.state = LVIS_SELECTED | LVIS_FOCUSED;
        SendMessageW(lv, LVM_SETITEMSTATE, i, &it as *const _ as LPARAM);
        SendMessageW(lv, LVM_ENSUREVISIBLE, i, 0);
    }
}

impl Workbench {
    fn ctl(&self, id: usize) -> HWND {
        self.c.get(&id).copied().unwrap_or(std::ptr::null_mut())
    }

    fn client(&self) -> Rect {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: our window.
        unsafe { GetClientRect(self.hwnd, &mut rc) };
        Rect::new(0, 0, rc.right, rc.bottom)
    }

    fn columns(&self) -> (Rect, Rect, Rect) {
        devbridge::columns(self.client(), GUTTER, TOP)
    }

    /// The game's rectangle in the center column (client coordinates).
    fn game_rect(&self) -> Rect {
        let (_, m, _) = self.columns();
        let area = Rect::new(
            m.x + PAD,
            m.y + HEAD + 8,
            m.w - 2 * PAD,
            m.h - HEAD - 8 - PAD,
        );
        devbridge::fit_aspect(area, self.aspect.0, self.aspect.1)
    }

    fn mv(&self, id: usize, r: Rect) {
        // SAFETY: our child window.
        unsafe { MoveWindow(self.ctl(id), r.x, r.y, r.w.max(1), r.h.max(1), 1) };
    }

    fn layout(&mut self) {
        let (l, _m, r) = self.columns();
        // left: console
        let li = Rect::new(l.x + PAD, l.y + HEAD, l.w - 2 * PAD, l.h - HEAD - PAD);
        let btn_h = 30;
        let input_h = 92;
        let out_h = (li.h - input_h - btn_h - 16).max(60);
        self.mv(ID_OUTPUT, Rect::new(li.x, li.y, li.w, out_h));
        let iy = li.y + out_h + 8;
        self.mv(ID_INPUT, Rect::new(li.x, iy, li.w, input_h));
        let by = iy + input_h + 8;
        let eval_w = if self.eval_on {
            0
        } else {
            (li.w * 42 / 100).max(110)
        };
        let rest = li.w - eval_w - if eval_w > 0 { 6 } else { 0 };
        let bw = (rest - 12) / 3;
        self.mv(ID_RUN, Rect::new(li.x, by, bw, btn_h));
        self.mv(ID_HELP, Rect::new(li.x + bw + 6, by, bw, btn_h));
        self.mv(
            ID_CLEAR,
            Rect::new(li.x + 2 * (bw + 6), by, rest - 2 * (bw + 6), btn_h),
        );
        // SAFETY: our child window.
        unsafe {
            ShowWindow(
                self.ctl(ID_EVALON),
                if self.eval_on { SW_HIDE } else { SW_SHOW },
            );
        }
        if eval_w > 0 {
            self.mv(
                ID_EVALON,
                Rect::new(li.x + li.w - eval_w, by, eval_w, btn_h),
            );
        }
        let ch = (self.completions.len().min(8) as i32) * 17 + 6;
        self.mv(ID_COMPLETIONS, Rect::new(li.x, iy - ch - 2, li.w, ch));
        // center: the game
        let g = self.game_rect();
        self.mv(ID_HOST, g);
        self.place_game();
        // right: inspector
        let ri = Rect::new(r.x + PAD, r.y + 8, r.w - 2 * PAD, r.h - 8 - PAD);
        let tw = (ri.w - 12) / 3;
        self.mv(ID_TAB_REQ, Rect::new(ri.x, ri.y, tw, 30));
        self.mv(ID_TAB_TABLE, Rect::new(ri.x + tw + 6, ri.y, tw, 30));
        self.mv(
            ID_TAB_TOOLS,
            Rect::new(ri.x + 2 * (tw + 6), ri.y, ri.w - 2 * (tw + 6), 30),
        );
        let cy = ri.y + 40;
        let ch = ri.bottom() - cy;
        // requests
        self.mv(ID_REQ_FILTER, Rect::new(ri.x, cy, ri.w, 28));
        let list_h = (ch - 28 - 8 - 30 - 8 - 8 - 32) * 46 / 100;
        self.mv(ID_REQ_LIST, Rect::new(ri.x, cy + 36, ri.w, list_h));
        let vy = cy + 36 + list_h + 8;
        self.mv(ID_REQ_PLAIN, Rect::new(ri.x, vy, 104, 26));
        self.mv(ID_REQ_RAW, Rect::new(ri.x + 110, vy, 72, 26));
        let sw = 140.min(ri.w - 190).max(90);
        self.mv(ID_REQ_REVEAL, Rect::new(ri.x + ri.w - sw, vy, sw, 26));
        let dy = vy + 32;
        let det_h = ri.bottom() - dy - 38;
        self.mv(ID_REQ_DETAIL, Rect::new(ri.x, dy, ri.w, det_h));
        let bw = (ri.w - 6) / 2;
        self.mv(ID_REQ_COPY, Rect::new(ri.x, ri.bottom() - 30, bw, 30));
        self.mv(
            ID_REQ_REPEAT,
            Rect::new(ri.x + bw + 6, ri.bottom() - 30, ri.w - bw - 6, 30),
        );
        // endpoint column takes the room left
        let fixed = 122 + 66 + 58 + 58 + 50 + 22;
        // SAFETY: our list view.
        unsafe {
            SendMessageW(
                self.ctl(ID_REQ_LIST),
                LVM_SETCOLUMNWIDTH,
                3,
                (ri.w - fixed).max(90) as LPARAM,
            );
        }
        // table
        self.mv(ID_TBL_SOURCE, Rect::new(ri.x, cy, ri.w, 400));
        let cw = 96;
        self.mv(ID_TBL_FILTER, Rect::new(ri.x, cy + 36, ri.w - cw - 6, 28));
        self.mv(ID_TBL_COUNT, Rect::new(ri.x + ri.w - cw, cy + 40, cw, 22));
        let tl_h = (ch - 72 - 38 - 8) * 64 / 100;
        self.mv(ID_TBL_LIST, Rect::new(ri.x, cy + 72, ri.w, tl_h));
        let ty = cy + 72 + tl_h + 8;
        self.mv(
            ID_TBL_DETAIL,
            Rect::new(ri.x, ty, ri.w, ri.bottom() - ty - 38),
        );
        self.mv(ID_TBL_COPY, Rect::new(ri.x, ri.bottom() - 30, ri.w, 30));
        // tools
        let mut y = cy;
        for id in [
            ID_T_RESYNC,
            ID_T_FETCH,
            ID_T_JSON,
            ID_T_CSV,
            ID_T_CLEAR,
            ID_T_FOLDER,
        ] {
            self.mv(id, Rect::new(ri.x, y, ri.w, 32));
            y += 38;
        }
        self.mv(ID_T_STATUS, Rect::new(ri.x, y + 2, ri.w, 58));
        y += 66;
        self.mv(ID_T_SCENES, Rect::new(ri.x, y, ri.w, 32));
        y += 40;
        self.mv(ID_T_SCENE_LIST, Rect::new(ri.x, y, ri.w, ri.bottom() - y));
        // SAFETY: our window.
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 1) };
    }

    fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
        TAB.with(|t| t.set(tab));
        let groups: [&[usize]; 3] = [
            &[
                ID_REQ_FILTER,
                ID_REQ_LIST,
                ID_REQ_DETAIL,
                ID_REQ_COPY,
                ID_REQ_REPEAT,
                ID_REQ_PLAIN,
                ID_REQ_RAW,
                ID_REQ_REVEAL,
            ],
            &[
                ID_TBL_SOURCE,
                ID_TBL_FILTER,
                ID_TBL_COUNT,
                ID_TBL_LIST,
                ID_TBL_DETAIL,
                ID_TBL_COPY,
            ],
            &[
                ID_T_RESYNC,
                ID_T_FETCH,
                ID_T_JSON,
                ID_T_CSV,
                ID_T_CLEAR,
                ID_T_FOLDER,
                ID_T_STATUS,
                ID_T_SCENES,
                ID_T_SCENE_LIST,
            ],
        ];
        for (i, g) in groups.iter().enumerate() {
            for id in g.iter() {
                // SAFETY: our child windows.
                unsafe { ShowWindow(self.ctl(*id), if i == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
        for id in [ID_TAB_REQ, ID_TAB_TABLE, ID_TAB_TOOLS] {
            // SAFETY: our child windows.
            unsafe { InvalidateRect(self.ctl(id), std::ptr::null(), 0) };
        }
        if tab == 1 && self.table.columns.is_empty() {
            // the game loads its Data.* catalogs after the bridge connects:
            // ask for the current list first, then open the default table
            if !self.send("sources", Pending::SourcesThenTable, &[]) {
                self.open_default_table();
            }
        }
        if tab == 2 {
            self.send_tool("scenes", &[]);
        }
        logf!(
            "workbench: tab {}",
            ["requests", "table", "tools"][tab.min(2)]
        );
    }

    fn open_default_table(&mut self) {
        let pick = ["Data.BaseCards", "snapshot.cards"]
            .iter()
            .find_map(|s| self.sources.iter().position(|x| x == s))
            .unwrap_or(0);
        if let Some(src) = self.sources.get(pick).cloned() {
            // SAFETY: our combo box.
            unsafe { SendMessageW(self.ctl(ID_TBL_SOURCE), CB_SETCURSEL, pick, 0) };
            self.load_table(&src);
        }
    }

    fn update_header(&mut self) {
        let conn = match (&self.bridge, self.connected) {
            (None, _) => "bridge off".to_string(),
            (Some(b), true) => format!("127.0.0.1:{} · connected", b.port),
            (Some(b), false) => format!("127.0.0.1:{} · waiting for the game", b.port),
        };
        let game = match self.embed {
            Embed::Waiting => "Waiting for the game window…".to_string(),
            Embed::Embedded => format!(
                "Embedded · {}:{} kept{}",
                self.aspect.0,
                self.aspect.1,
                if self.scene.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", self.scene)
                }
            ),
            Embed::Docked => format!(
                "Docked over this column (Windows refused embedding) · {}:{}",
                self.aspect.0, self.aspect.1
            ),
            Embed::Ended => "The game closed".to_string(),
        };
        let eval = if self.eval_on {
            "Lua eval ON · local only"
        } else {
            "Lua eval OFF"
        };
        HEADER_TEXT.with(|h| *h.borrow_mut() = (conn, game, eval.to_string()));
        // SAFETY: our window.
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
    }

    // ------------------------------------------------------------ console
    fn append_output(&mut self, s: &str) {
        let h = self.ctl(ID_OUTPUT);
        let text = devbridge::crlf(s);
        // SAFETY: our edit control; NUL-terminated text.
        unsafe {
            let mut n = GetWindowTextLengthW(h);
            if n > 1_500_000 {
                let keep = get_text(h);
                let cut: String = keep.chars().skip(keep.chars().count() / 2).collect();
                set_text(h, &cut);
                n = GetWindowTextLengthW(h);
            }
            let w = wide(&text);
            SendMessageW(h, EM_SETSEL, n as WPARAM, n as LPARAM);
            SendMessageW(h, EM_REPLACESEL, 0, w.as_ptr() as LPARAM);
            SendMessageW(h, EM_SCROLLCARET, 0, 0);
        }
    }

    /// How many monospace characters fit on one line of the console output
    /// (its formatting rectangle over the width of the console font).
    fn console_cols(&self) -> usize {
        let h = self.ctl(ID_OUTPUT);
        // SAFETY: our edit control; the DC is released before returning.
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            SendMessageW(h, EM_GETRECT, 0, &mut r as *mut RECT as LPARAM);
            let width = r.right - r.left;
            let dc = GetDC(h);
            let old = SelectObject(dc, self.fonts.mono as HGDIOBJ);
            let sample = wide("MMMMMMMMMM");
            let mut sz: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(dc, sample.as_ptr(), 10, &mut sz);
            SelectObject(dc, old);
            ReleaseDC(h, dc);
            let cell = (sz.cx as f32 / 10.0).max(1.0);
            // one cell of slack so a full line never touches the edge
            ((width as f32 / cell) as usize).saturating_sub(1).max(20)
        }
    }

    /// The built-in guide, re-flowed to the console column so it wraps
    /// instead of scrolling sideways.
    fn show_help(&mut self) {
        let cols = self.console_cols();
        self.append_output(&devbridge::wrap_to(devbridge::HELP, cols));
        logf!("workbench: help shown (wrapped to {cols} columns)");
    }

    fn next_seq(&mut self, p: Pending) -> u64 {
        self.seq += 1;
        self.pending.insert(self.seq, p);
        self.seq
    }

    fn send(&mut self, kind: &str, p: Pending, fields: &[(&str, &str)]) -> bool {
        let seq = self.next_seq(p);
        let line = devbridge::command(kind, seq, fields);
        let ok = self.bridge.as_ref().is_some_and(|b| b.send(&line));
        if !ok {
            self.pending.remove(&seq);
        }
        ok
    }

    fn run_input(&mut self) {
        let input = self.ctl(ID_INPUT);
        let code = get_text(input);
        let code = code.trim_end().to_string();
        if code.trim().is_empty() {
            return;
        }
        self.hide_completions();
        self.history.push(&code);
        let _ = std::fs::write(
            self.log_dir.join("fruitcraft-console-history.txt"),
            self.history.serialize(),
        );
        set_text(input, "");
        let shown: String = code
            .lines()
            .enumerate()
            .map(|(i, l)| format!("{}{l}\r\n", if i == 0 { "› " } else { "  " }))
            .collect();
        self.append_output(&shown);
        match code.trim() {
            "help" | "?" => {
                self.show_help();
                return;
            }
            "clear" | "cls" => {
                set_text(self.ctl(ID_OUTPUT), "");
                return;
            }
            "history" => {
                let list: String = self
                    .history
                    .items
                    .iter()
                    .enumerate()
                    .map(|(i, h)| format!("{:>3}  {}\r\n", i + 1, h.replace('\n', " ⏎ ")))
                    .collect();
                self.append_output(&list);
                return;
            }
            "eval on" => {
                self.turn_eval_on();
                return;
            }
            _ => {}
        }
        if let Some(w) = devbridge::req_word(&code) {
            self.print_requests(w);
            return;
        }
        if !self.connected {
            self.append_output("✖ the game is not connected (yet)\r\n");
            return;
        }
        if !self.eval_on {
            self.append_output("✖ Lua eval is off — debug.config lua_console = 0. Use the button or type: eval on\r\n");
            logf!("workbench: eval refused (lua_console = 0)");
            return;
        }
        self.send("eval", Pending::Eval, &[("code", &code)]);
    }

    fn turn_eval_on(&mut self) {
        match debugcfg::save(&self.debug_path, "lua_console", "1") {
            Ok(_) => logf!("workbench: debug.config lua_console = 1"),
            Err(e) => logf!("workbench: writing {}: {e}", self.debug_path.display()),
        }
        self.eval_on = true;
        EVAL_ON.with(|e| e.set(true));
        if self.connected {
            self.send("evalon", Pending::Other, &[]);
        }
        self.append_output(
            "Lua eval is ON (this game process only; the server side stays read-only)\r\n",
        );
        logf!("workbench: Lua eval turned on");
        self.layout();
        self.update_header();
    }

    fn request_completion(&mut self) {
        if self.ctl(ID_COMPLETIONS).is_null() {
            return;
        }
        // SAFETY: our list box.
        let visible = unsafe { SendMessageW(self.ctl(ID_COMPLETIONS), LB_GETCOUNT, 0, 0) } > 0
            && !self.completions.is_empty();
        if visible {
            self.accept_completion();
            return;
        }
        let text = get_text(self.ctl(ID_INPUT));
        let local: Vec<String> = devbridge::LOCAL_COMMANDS
            .iter()
            .filter(|c| {
                !text.is_empty() && c.starts_with(text.trim()) && !text.contains(['.', ':'])
            })
            .map(|c| c.to_string())
            .collect();
        if !self.connected {
            self.show_completions(local, &text);
            return;
        }
        self.send("complete", Pending::Complete, &[("text", &text)]);
    }

    fn show_completions(&mut self, mut items: Vec<String>, text: &str) {
        items.sort();
        items.dedup();
        let target = devbridge::completion_target(text).to_string();
        logf!(
            "workbench: complete '{}' -> {} ({})",
            target,
            items.len(),
            items.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
        );
        let input = self.ctl(ID_INPUT);
        if items.len() == 1 {
            let t = devbridge::apply_completion(text, &items[0]);
            set_text(input, &t);
            self.caret_end();
            self.hide_completions();
            return;
        }
        if items.is_empty() {
            self.hide_completions();
            return;
        }
        // extend to the common prefix first
        let lasts: Vec<String> = items
            .iter()
            .map(|s| s.rsplit(['.', ':']).next().unwrap_or(s).to_string())
            .collect();
        let common = devbridge::common_prefix(&lasts);
        let cur_last = target
            .rsplit(['.', ':'])
            .next()
            .unwrap_or(&target)
            .to_string();
        if common.len() > cur_last.len() {
            let t = devbridge::apply_completion(text, &common);
            set_text(input, &t);
            self.caret_end();
        }
        self.completions = items;
        let lb = self.ctl(ID_COMPLETIONS);
        // SAFETY: our list box; NUL-terminated strings.
        unsafe {
            SendMessageW(lb, LB_RESETCONTENT, 0, 0);
            for it in &self.completions {
                let w = wide(it);
                SendMessageW(lb, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            }
            SendMessageW(lb, LB_SETCURSEL, 0, 0);
        }
        self.layout();
        // SAFETY: our list box.
        unsafe { ShowWindow(lb, SW_SHOW) };
    }

    fn hide_completions(&mut self) {
        self.completions.clear();
        let lb = self.ctl(ID_COMPLETIONS);
        // SAFETY: our list box.
        unsafe {
            SendMessageW(lb, LB_RESETCONTENT, 0, 0);
            ShowWindow(lb, SW_HIDE);
        }
    }

    fn move_completion(&mut self, down: bool) {
        let lb = self.ctl(ID_COMPLETIONS);
        // SAFETY: our list box.
        unsafe {
            let n = SendMessageW(lb, LB_GETCOUNT, 0, 0);
            if n <= 0 {
                return;
            }
            let cur = SendMessageW(lb, LB_GETCURSEL, 0, 0).max(0);
            let next = if down {
                (cur + 1).min(n - 1)
            } else {
                (cur - 1).max(0)
            };
            SendMessageW(lb, LB_SETCURSEL, next as usize, 0);
        }
    }

    fn accept_completion(&mut self) {
        let lb = self.ctl(ID_COMPLETIONS);
        // SAFETY: our list box; buffer sized from the item length.
        let choice = unsafe {
            let i = SendMessageW(lb, LB_GETCURSEL, 0, 0);
            if i < 0 {
                None
            } else {
                let n = SendMessageW(lb, LB_GETTEXTLEN, i as usize, 0).max(0) as usize;
                let mut buf = vec![0u16; n + 1];
                SendMessageW(lb, LB_GETTEXT, i as usize, buf.as_mut_ptr() as LPARAM);
                Some(String::from_utf16_lossy(&buf[..n]))
            }
        };
        if let Some(c) = choice {
            let input = self.ctl(ID_INPUT);
            let t = devbridge::apply_completion(&get_text(input), &c);
            set_text(input, &t);
            self.caret_end();
        }
        self.hide_completions();
        // SAFETY: our edit control.
        unsafe { SetFocus(self.ctl(ID_INPUT)) };
    }

    fn caret_end(&self) {
        let h = self.ctl(ID_INPUT);
        // SAFETY: our edit control.
        unsafe {
            let n = GetWindowTextLengthW(h);
            SendMessageW(h, EM_SETSEL, n as WPARAM, n as LPARAM);
        }
    }

    fn history_step(&mut self, older: bool) {
        let item = if older {
            self.history.older()
        } else {
            self.history.newer()
        };
        if let Some(s) = item.map(str::to_string) {
            set_text(self.ctl(ID_INPUT), &devbridge::crlf(&s));
            self.caret_end();
        }
    }

    // ------------------------------------------------------------ bridge
    fn on_connected(&mut self, hello: &str) {
        self.connected = true;
        let v = json::parse(hello.trim()).unwrap_or(Value::Null);
        logf!(
            "workbench: game connected (Lua {}, profile {})",
            v.get("lua").str().unwrap_or("?"),
            v.get("profile").int().unwrap_or(0)
        );
        self.append_output(&format!(
            "connected to the game (127.0.0.1, {}) — Lua eval {}\r\n",
            v.get("lua").str().unwrap_or("Lua"),
            if self.eval_on { "on" } else { "off" }
        ));
        if self.eval_on {
            self.send("evalon", Pending::Other, &[]);
        }
        self.send("sources", Pending::Other, &[]);
        self.update_header();
    }

    fn on_line(&mut self, line: &str) {
        let Ok(v) = json::parse(line.trim()) else {
            return;
        };
        let seq = v.get("seq").int().unwrap_or(0) as u64;
        let pending = self.pending.remove(&seq);
        match v.get("t").str().unwrap_or("") {
            "req" | "res" | "blocked" | "resdec" | "revealed" => self.on_request(&v),
            "evalres" => {
                let mut s = String::new();
                for l in v.get("out").arr() {
                    s.push_str(l.str().unwrap_or(""));
                    s.push_str("\r\n");
                }
                if v.get("ok").bool() == Some(true) {
                    if let Some(r) = v.get("ret").str() {
                        s.push_str(r);
                        s.push_str("\r\n");
                    }
                    let first: String = v
                        .get("ret")
                        .str()
                        .unwrap_or("(no value)")
                        .chars()
                        .take(80)
                        .collect();
                    logf!(
                        "workbench: eval #{seq} ok: {}",
                        first.replace(['\r', '\n'], " ")
                    );
                } else {
                    let e = v.get("err").str().unwrap_or("error");
                    s.push_str(&format!("✖ {e}\r\n"));
                    let first: String = e.chars().take(120).collect();
                    logf!("workbench: eval #{seq} error: {first}");
                }
                self.append_output(&s);
            }
            "evalon" => logf!("workbench: the game confirmed Lua eval on"),
            "lock" => {
                logf!("workbench: the game locked the server side read-only for this session");
                self.append_output(
                    "Server side locked read-only until the game restarts: every non-read request \
                     (from the console, from game code it scheduled, or from the game itself) is BLOCKED.\r\n\
                     سمت سرور تا بستن بازی فقط‌خواندنی شد.\r\n",
                );
            }
            "completions" if pending == Some(Pending::Complete) => {
                let items: Vec<String> = v
                    .get("items")
                    .arr()
                    .iter()
                    .filter_map(|x| x.str().map(str::to_string))
                    .collect();
                let text = get_text(self.ctl(ID_INPUT));
                self.show_completions(items, &text);
            }
            "sources" => {
                self.sources = v
                    .get("items")
                    .arr()
                    .iter()
                    .filter_map(|x| x.str().map(str::to_string))
                    .collect();
                self.fill_sources();
                logf!("workbench: {} table sources", self.sources.len());
                if pending == Some(Pending::SourcesThenTable) {
                    self.open_default_table();
                }
            }
            "table" => {
                let t = Table::from_message(&v);
                self.show_table(t);
            }
            "scenes" => {
                let cur = v.get("current").str().unwrap_or("").to_string();
                let over = v.get("overlay").str().unwrap_or("").to_string();
                let lb = self.ctl(ID_T_SCENE_LIST);
                let items = v.get("items").arr();
                // SAFETY: our list box; NUL-terminated strings.
                unsafe {
                    SendMessageW(lb, LB_RESETCONTENT, 0, 0);
                    for it in items {
                        let name = it.str().unwrap_or("");
                        let mark = if name == cur {
                            "▶ "
                        } else if name == over {
                            "◆ "
                        } else {
                            "   "
                        };
                        let w = wide(&format!("{mark}{name}"));
                        SendMessageW(lb, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
                    }
                }
                if !cur.is_empty() {
                    self.scene = cur.clone();
                    self.update_header();
                }
                self.tool_status = format!(
                    "Scene: {}{} · {} scenes (double-click: put gotoScene in the console)",
                    if cur.is_empty() { "—" } else { &cur },
                    if over.is_empty() {
                        String::new()
                    } else {
                        format!(" + {over}")
                    },
                    items.len()
                );
                set_text(self.ctl(ID_T_STATUS), &self.tool_status);
                logf!(
                    "workbench: scenes: current {cur}, overlay {over}, {} known",
                    items.len()
                );
            }
            "scene" => {
                if v.get("call").str() == Some("gotoScene") {
                    self.scene = v.get("target").str().unwrap_or("").to_string();
                    self.update_header();
                }
            }
            "done" => {
                let what = v.get("what").str().unwrap_or("?");
                let ok = v.get("ok").bool() == Some(true);
                let note = v.get("note").str().unwrap_or("");
                logf!("workbench: tool {what} ok={ok} {note}");
                self.tool_status = format!("{} {} {}", if ok { "✔" } else { "✖" }, what, note);
                set_text(self.ctl(ID_T_STATUS), &self.tool_status);
                if what == "resync" && self.table.source.starts_with("snapshot.") {
                    let s = self.table.source.clone();
                    self.load_table(&s);
                }
            }
            "error" => {
                let e = v.get("err").str().unwrap_or("error");
                logf!(
                    "workbench: game side error: {}",
                    e.chars().take(160).collect::<String>()
                );
                self.append_output(&format!("✖ {e}\r\n"));
            }
            _ => {}
        }
    }

    fn on_request(&mut self, v: &Value) {
        let kind = v.get("t").str().unwrap_or("").to_string();
        let Some(i) = self.requests.apply(v) else {
            return;
        };
        let r = &self.requests.list[i];
        if (kind == "res" || kind == "blocked") && self.logged_requests < 400 {
            self.logged_requests += 1;
            logf!(
                "workbench: NET {} {} {} {} {}ms{}",
                r.kind.label(),
                r.method,
                r.endpoint,
                r.status_text(),
                r.ms_text(),
                if r.req_dec.is_some() {
                    " (request decoded)"
                } else {
                    ""
                }
            );
        }
        if kind == "resdec" && self.logged_requests < 400 {
            self.logged_requests += 1;
            logf!(
                "workbench: DECODED #{} {} {}: request {}, answer {} chars via the game's {}",
                r.id,
                r.method,
                r.endpoint,
                if r.req_dec.is_some() {
                    format!("via the game's {}", r.req_via)
                } else {
                    "not encoded".into()
                },
                r.res_dec.as_ref().map(|d| d.chars().count()).unwrap_or(0),
                r.res_via
            );
        }
        if kind == "revealed" {
            logf!("workbench: secrets shown locally for request #{}", r.id);
        }
        let auto = self.req_selected.is_none()
            && r.endpoint == "player/load"
            && (r.res_dec.is_some() || r.status.is_some());
        let id = r.id;
        if kind != "resdec" && kind != "revealed" {
            self.refresh_requests();
        }
        if auto {
            if let Some(pos) = self
                .req_view
                .iter()
                .position(|&k| self.requests.list[k].id == id)
            {
                select_row(self.ctl(ID_REQ_LIST), pos);
                self.req_selected = Some(id);
                self.show_selected();
            }
        } else if self.req_selected == Some(id) {
            self.show_selected();
        }
    }

    /// The selected request in the detail panel, in the chosen view; with
    /// "show secrets" on, asks the game for the unmasked copy first.
    fn show_selected(&mut self) {
        let Some(id) = self.req_selected else {
            self.set_detail("");
            return;
        };
        let Some(r) = self.requests.by_id(id) else {
            return;
        };
        if self.reveal {
            let complete = r.res_dec.is_some() || r.status.is_some();
            let have = r
                .revealed
                .as_ref()
                .is_some_and(|x| x.res.is_some() || r.res_dec.is_none());
            if !have && self.reveal_asked.insert((id, complete)) {
                let sid = id.to_string();
                self.send("reveal", Pending::Other, &[("id", &sid)]);
            }
        }
        let Some(r) = self.requests.by_id(id) else {
            return;
        };
        let d = r.detail_view(self.view, self.reveal);
        self.set_detail(&d);
    }

    fn set_view(&mut self, view: DetailView) {
        self.view = view;
        RAW_VIEW.with(|c| c.set(view == DetailView::Raw));
        for id in [ID_REQ_PLAIN, ID_REQ_RAW] {
            // SAFETY: our child windows.
            unsafe { InvalidateRect(self.ctl(id), std::ptr::null(), 0) };
        }
        logf!(
            "workbench: request view {}",
            if view == DetailView::Raw {
                "raw"
            } else {
                "plain (decoded)"
            }
        );
        self.show_selected();
    }

    fn toggle_reveal(&mut self) {
        self.reveal = !self.reveal;
        REVEAL.with(|c| c.set(self.reveal));
        set_text(
            self.ctl(ID_REQ_REVEAL),
            if self.reveal {
                "Hide secrets"
            } else {
                "Show secrets"
            },
        );
        if !self.reveal {
            // forget the unmasked copies
            for r in self.requests.list.iter_mut() {
                r.revealed = None;
            }
            self.reveal_asked.clear();
        }
        logf!(
            "workbench: secrets {}",
            if self.reveal {
                "shown (local only)"
            } else {
                "masked"
            }
        );
        self.show_selected();
    }

    /// `req`, `req <n>`, `last` in the console: decoded request + answer.
    fn print_requests(&mut self, w: ReqWord) {
        let text = match w {
            ReqWord::List => self.requests.summary(25),
            ReqWord::One(n) => match self.requests.by_id(n) {
                Some(r) => r.detail_view(DetailView::Plain, self.reveal) + "\r\n",
                None => format!("✖ no request #{n} (type req for the list)\r\n"),
            },
            ReqWord::Last => match self.requests.last() {
                Some(r) => r.detail_view(DetailView::Plain, self.reveal) + "\r\n",
                None => "(no requests yet)\r\n".into(),
            },
        };
        logf!(
            "workbench: console printed requests ({:?}, {} chars)",
            w,
            text.len()
        );
        self.append_output(&text);
    }

    fn refresh_requests(&mut self) {
        let f = get_text(self.ctl(ID_REQ_FILTER));
        self.req_view = self.requests.visible(&f);
        let lv = self.ctl(ID_REQ_LIST);
        // SAFETY: our list view (owner data).
        unsafe {
            SendMessageW(
                lv,
                LVM_SETITEMCOUNT,
                self.req_view.len(),
                0x2, /* LVSICF_NOSCROLL */
            );
            InvalidateRect(lv, std::ptr::null(), 0);
        }
    }

    fn set_detail(&self, s: &str) {
        let shown: String = if s.len() > 2_000_000 {
            format!(
                "{}\r\n… ({} bytes, copy for the rest)",
                &s[..s.floor_char_boundary_compat(2_000_000)],
                s.len()
            )
        } else {
            s.to_string()
        };
        set_text(self.ctl(ID_REQ_DETAIL), &shown);
    }

    // ------------------------------------------------------------ tables
    fn fill_sources(&mut self) {
        let mut all: Vec<String> = [
            "snapshot.cards",
            "snapshot.heroes",
            "snapshot.achievements",
            "snapshot.buildings",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        for s in &self.sources {
            if !all.contains(s) {
                all.push(s.clone());
            }
        }
        self.sources = all;
        let cb = self.ctl(ID_TBL_SOURCE);
        // SAFETY: our combo box; NUL-terminated strings.
        unsafe {
            SendMessageW(cb, CB_RESETCONTENT, 0, 0);
            for s in &self.sources {
                let w = wide(s);
                SendMessageW(cb, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            }
            if let Some(i) = self.sources.iter().position(|s| *s == self.table.source) {
                SendMessageW(cb, CB_SETCURSEL, i, 0);
            }
        }
    }

    fn load_table(&mut self, source: &str) {
        logf!("workbench: table request {source}");
        if let Some(key) = source.strip_prefix("snapshot.") {
            let key = if key == "achievements" {
                "achievement_list"
            } else {
                key
            };
            let folder = crate::account::read_game_info(&self.info_file).folder;
            let text = folder
                .as_ref()
                .and_then(|f| std::fs::read_to_string(f.join("profile-snapshot.json")).ok());
            let t = match text.as_deref().map(json::parse) {
                Some(Ok(v)) => {
                    let mut t = Table::from_records(source, v.get(key).arr());
                    t.note = format!(
                        "profile-snapshot.json · synced {}",
                        v.get("synced_at_text").str().unwrap_or("?")
                    );
                    t
                }
                _ => Table {
                    source: source.into(),
                    columns: vec!["note".into()],
                    rows: vec![vec![
                        "no profile snapshot yet (the game writes it after player/load)".into(),
                    ]],
                    images: vec![None],
                    note: String::new(),
                },
            };
            self.show_table(t);
            return;
        }
        if !self.send("table", Pending::Table, &[("source", source)]) {
            self.tool_status = "the game is not connected".into();
        }
    }

    fn show_table(&mut self, t: Table) {
        let lv = self.ctl(ID_TBL_LIST);
        // SAFETY: our list view.
        unsafe {
            for _ in 0..self.table.columns.len().max(1) {
                SendMessageW(lv, LVM_DELETECOLUMN, 0, 0);
            }
        }
        self.table = t;
        self.sort = None;
        let r = self.columns().2;
        let n = self.table.columns.len().max(1);
        let first = 150;
        let rest = ((r.w - 2 * PAD - first - 20) / (n as i32 - 1).max(1)).max(70);
        for (i, c) in self.table.columns.iter().enumerate() {
            // SAFETY: our list view.
            unsafe { insert_column(lv, i, c, if i == 0 { first } else { rest }) };
        }
        let found = self
            .table
            .images
            .iter()
            .filter(|x| x.as_ref().is_some_and(|p| self.spec_data.join(p).is_file()))
            .count();
        logf!(
            "workbench: table {}: {} rows, {} columns, {} images ({} files found) {}",
            self.table.source,
            self.table.rows.len(),
            self.table.columns.len(),
            self.table.images.iter().filter(|x| x.is_some()).count(),
            found,
            self.table.note
        );
        self.fill_sources();
        self.refresh_table();
        set_text(self.ctl(ID_TBL_DETAIL), &devbridge::crlf(&self.table.note));
    }

    fn refresh_table(&mut self) {
        let f = get_text(self.ctl(ID_TBL_FILTER));
        let (col, asc) = match self.sort {
            Some((c, a)) => (Some(c), a),
            None => (None, true),
        };
        self.tbl_view = self.table.view(col, asc, &f);
        if !f.trim().is_empty() {
            logf!(
                "workbench: table filter '{}': {} rows",
                f.trim(),
                self.tbl_view.len()
            );
        }
        set_text(
            self.ctl(ID_TBL_COUNT),
            &format!("{} / {}", self.tbl_view.len(), self.table.rows.len()),
        );
        let lv = self.ctl(ID_TBL_LIST);
        // SAFETY: our list view (owner data).
        unsafe {
            SendMessageW(lv, LVM_SETITEMCOUNT, self.tbl_view.len(), 0);
            InvalidateRect(lv, std::ptr::null(), 0);
        }
    }

    fn image_for(&mut self, rel: &str) -> i32 {
        if let Some(i) = self.image_index.get(rel) {
            return *i;
        }
        let idx = match art::load_png(&self.spec_data.join(rel)) {
            Ok(img) => {
                let fit = art::fit_into(&img, ICON, ICON);
                let mut cell = Image::new(ICON, ICON, 0);
                art::blit(&mut cell, &fit, (ICON - fit.w) / 2, (ICON - fit.h) / 2);
                let pm = art::premultiplied(&cell);
                // SAFETY: a 32-bit top-down DIB filled from our pixels, then
                // copied into the image list and deleted.
                unsafe {
                    let mut bmi: BITMAPINFO = std::mem::zeroed();
                    bmi.bmiHeader = BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: ICON,
                        biHeight: -ICON,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    };
                    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
                    let hbm: HBITMAP = CreateDIBSection(
                        std::ptr::null_mut(),
                        &bmi,
                        DIB_RGB_COLORS,
                        &mut bits,
                        std::ptr::null_mut(),
                        0,
                    );
                    if hbm.is_null() || bits.is_null() {
                        -1
                    } else {
                        std::ptr::copy_nonoverlapping(
                            pm.px.as_ptr(),
                            bits as *mut u32,
                            pm.px.len(),
                        );
                        let i = ImageList_Add(self.images, hbm, std::ptr::null_mut());
                        DeleteObject(hbm as HGDIOBJ);
                        i
                    }
                }
            }
            Err(_) => -1,
        };
        self.image_index.insert(rel.to_string(), idx);
        idx
    }

    // ------------------------------------------------------------ tools
    fn send_tool(&mut self, kind: &'static str, fields: &[(&str, &str)]) {
        if !self.send(kind, Pending::Tool(kind), fields) {
            self.tool_status = format!("✖ {kind}: the game is not connected");
            set_text(self.ctl(ID_T_STATUS), &self.tool_status);
        }
    }

    fn export(&mut self, ext: &str) {
        let dir = self.log_dir.join("exports");
        let _ = std::fs::create_dir_all(&dir);
        let stamp: String = crate::log::timestamp_utc(std::time::SystemTime::now())
            .chars()
            .filter(|c| c.is_ascii_digit())
            .take(14)
            .collect();
        let mut written = Vec::new();
        let req = if ext == "json" {
            self.requests.to_json()
        } else {
            self.requests.to_csv()
        };
        let p = dir.join(format!("fruitcraft-requests-{stamp}.{ext}"));
        if std::fs::write(&p, req).is_ok() {
            written.push(p);
        }
        if !self.table.columns.is_empty() {
            let name: String = self
                .table
                .source
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let body = if ext == "json" {
                self.table.to_json(&self.tbl_view)
            } else {
                self.table.to_csv(&self.tbl_view)
            };
            let p = dir.join(format!("fruitcraft-table-{name}-{stamp}.{ext}"));
            if std::fs::write(&p, body).is_ok() {
                written.push(p);
            }
        }
        for p in &written {
            logf!("workbench: exported {}", p.display());
        }
        self.tool_status = format!("✔ {} file(s) → {}", written.len(), dir.display());
        set_text(self.ctl(ID_T_STATUS), &self.tool_status);
    }

    fn command(&mut self, id: usize, code: u32) {
        match (id, code) {
            (ID_RUN, BN_CLICKED) => self.run_input(),
            (ID_HELP, BN_CLICKED) => self.show_help(),
            (ID_CLEAR, BN_CLICKED) => set_text(self.ctl(ID_OUTPUT), ""),
            (ID_EVALON, BN_CLICKED) => self.turn_eval_on(),
            (ID_TAB_REQ, BN_CLICKED) => self.set_tab(0),
            (ID_TAB_TABLE, BN_CLICKED) => self.set_tab(1),
            (ID_TAB_TOOLS, BN_CLICKED) => self.set_tab(2),
            (ID_REQ_FILTER, EN_CHANGE) => self.refresh_requests(),
            (ID_REQ_PLAIN, BN_CLICKED) => self.set_view(DetailView::Plain),
            (ID_REQ_RAW, BN_CLICKED) => self.set_view(DetailView::Raw),
            (ID_REQ_REVEAL, BN_CLICKED) => self.toggle_reveal(),
            (ID_REQ_COPY, BN_CLICKED) => {
                let t = get_text(self.ctl(ID_REQ_DETAIL));
                shell::copy_text(self.hwnd, &t);
                logf!("workbench: request detail copied ({} chars)", t.len());
            }
            (ID_REQ_REPEAT, BN_CLICKED) => {
                let ep = self
                    .req_selected
                    .and_then(|id| self.requests.list.iter().find(|r| r.id == id))
                    .map(|r| r.endpoint.clone())
                    .unwrap_or_else(|| "player/load".into());
                if devbridge::is_read_endpoint(&ep) {
                    self.send_tool("refetch", &[("endpoint", &ep)]);
                } else {
                    logf!("workbench: repeat refused for {ep} (not a read endpoint)");
                    self.set_detail(&format!(
                        "Not repeated: {ep} is not one of the game's read endpoints.\r\nThe workbench is read-only on the server side."
                    ));
                }
            }
            (ID_TBL_SOURCE, CBN_SELCHANGE) => {
                // SAFETY: our combo box.
                let i = unsafe { SendMessageW(self.ctl(ID_TBL_SOURCE), CB_GETCURSEL, 0, 0) };
                if i >= 0 {
                    if let Some(s) = self.sources.get(i as usize).cloned() {
                        self.load_table(&s);
                    }
                }
            }
            (ID_TBL_FILTER, EN_CHANGE) => self.refresh_table(),
            (ID_TBL_COPY, BN_CLICKED) => {
                let t = get_text(self.ctl(ID_TBL_DETAIL));
                shell::copy_text(self.hwnd, &t);
            }
            (ID_T_RESYNC, BN_CLICKED) => self.send_tool("resync", &[]),
            (ID_T_FETCH, BN_CLICKED) => self.send_tool("refetch", &[("endpoint", "player/load")]),
            (ID_T_JSON, BN_CLICKED) => self.export("json"),
            (ID_T_CSV, BN_CLICKED) => self.export("csv"),
            (ID_T_CLEAR, BN_CLICKED) => {
                // SAFETY: the image list is ours; the list view keeps using it.
                unsafe {
                    windows_sys::Win32::UI::Controls::ImageList_Remove(self.images, -1);
                }
                self.image_index.clear();
                self.send_tool("clearcache", &[]);
                // SAFETY: our list view.
                unsafe { InvalidateRect(self.ctl(ID_TBL_LIST), std::ptr::null(), 0) };
            }
            (ID_T_FOLDER, BN_CLICKED) => {
                match crate::account::read_game_info(&self.info_file).folder {
                    Some(f) => {
                        logf!("workbench: opening save folder {}", f.display());
                        shell::open(&f);
                    }
                    None => {
                        self.tool_status = "✖ the game has not reported its save folder yet".into();
                        set_text(self.ctl(ID_T_STATUS), &self.tool_status);
                    }
                }
            }
            (ID_T_SCENES, BN_CLICKED) => self.send_tool("scenes", &[]),
            (ID_T_SCENE_LIST, LBN_DBLCLK) => {
                let lb = self.ctl(ID_T_SCENE_LIST);
                // SAFETY: our list box; buffer sized from the item length.
                let name = unsafe {
                    let i = SendMessageW(lb, LB_GETCURSEL, 0, 0);
                    if i < 0 {
                        return;
                    }
                    let n = SendMessageW(lb, LB_GETTEXTLEN, i as usize, 0).max(0) as usize;
                    let mut buf = vec![0u16; n + 1];
                    SendMessageW(lb, LB_GETTEXT, i as usize, buf.as_mut_ptr() as LPARAM);
                    String::from_utf16_lossy(&buf[..n])
                };
                let name = name.trim_start_matches(['▶', '◆', ' ']).to_string();
                set_text(
                    self.ctl(ID_INPUT),
                    &format!("composer.gotoScene(\"{name}\")"),
                );
                self.caret_end();
            }
            (ID_COMPLETIONS, LBN_DBLCLK) => self.accept_completion(),
            _ => {}
        }
    }

    fn notify(&mut self, lparam: LPARAM) -> Option<LRESULT> {
        // SAFETY: lparam is an NMHDR from a child control of ours.
        let hdr = unsafe { &*(lparam as *const windows_sys::Win32::UI::Controls::NMHDR) };
        let id = hdr.idFrom;
        match hdr.code {
            LVN_GETDISPINFOW => {
                // SAFETY: the list view's NMLVDISPINFOW for this notification.
                let di = unsafe { &mut *(lparam as *mut NMLVDISPINFOW) };
                let row = di.item.iItem.max(0) as usize;
                let sub = di.item.iSubItem.max(0) as usize;
                let text: String = if id == ID_REQ_LIST {
                    let Some(&k) = self.req_view.get(row) else {
                        return Some(0);
                    };
                    let r = &self.requests.list[k];
                    match sub {
                        0 => format!("#{} {}", r.id, r.time),
                        1 => format!(" {} ", r.kind.label()),
                        2 => r.method.clone(),
                        3 => r.endpoint.clone(),
                        4 => r.status_text(),
                        _ => r.ms_text(),
                    }
                } else if id == ID_TBL_LIST {
                    let Some(&k) = self.tbl_view.get(row) else {
                        return Some(0);
                    };
                    if sub == 0 && di.item.mask & LVIF_IMAGE != 0 {
                        let img = self.table.images.get(k).cloned().flatten();
                        di.item.iImage = match img {
                            Some(p) => self.image_for(&p),
                            None => -1,
                        };
                    }
                    self.table.rows[k].get(sub).cloned().unwrap_or_default()
                } else {
                    return None;
                };
                if di.item.mask & LVIF_TEXT != 0
                    && !di.item.pszText.is_null()
                    && di.item.cchTextMax > 0
                {
                    let w: Vec<u16> = text
                        .encode_utf16()
                        .take(di.item.cchTextMax as usize - 1)
                        .collect();
                    // SAFETY: the buffer the list view gave us, cchTextMax units long.
                    unsafe {
                        std::ptr::copy_nonoverlapping(w.as_ptr(), di.item.pszText, w.len());
                        *di.item.pszText.add(w.len()) = 0;
                    }
                }
                Some(0)
            }
            LVN_ITEMCHANGED => {
                // SAFETY: the list view's NMLISTVIEW.
                let nm = unsafe { &*(lparam as *const NMLISTVIEW) };
                if nm.uNewState & LVIS_SELECTED == 0 {
                    return Some(0);
                }
                let row = nm.iItem;
                if row < 0 {
                    return Some(0);
                }
                if id == ID_REQ_LIST {
                    if let Some(&k) = self.req_view.get(row as usize) {
                        self.req_selected = Some(self.requests.list[k].id);
                        self.show_selected();
                    }
                } else if id == ID_TBL_LIST {
                    if let Some(&k) = self.tbl_view.get(row as usize) {
                        set_text(
                            self.ctl(ID_TBL_DETAIL),
                            &devbridge::crlf(&self.table.row_json(k)),
                        );
                    }
                }
                Some(0)
            }
            LVN_COLUMNCLICK if id == ID_TBL_LIST => {
                // SAFETY: the list view's NMLISTVIEW.
                let nm = unsafe { &*(lparam as *const NMLISTVIEW) };
                let col = nm.iSubItem.max(0) as usize;
                self.sort = match self.sort {
                    Some((c, asc)) if c == col => Some((c, !asc)),
                    _ => Some((col, true)),
                };
                logf!(
                    "workbench: table sorted by {} {}",
                    self.table.columns.get(col).cloned().unwrap_or_default(),
                    if self.sort.is_some_and(|s| s.1) {
                        "ascending"
                    } else {
                        "descending"
                    }
                );
                self.refresh_table();
                Some(0)
            }
            NM_CUSTOMDRAW if id == ID_REQ_LIST => {
                // SAFETY: the list view's NMLVCUSTOMDRAW.
                let cd = unsafe { &mut *(lparam as *mut NMLVCUSTOMDRAW) };
                let stage = cd.nmcd.dwDrawStage;
                if stage == CDDS_PREPAINT {
                    return Some(CDRF_NOTIFYITEMDRAW);
                }
                if stage == CDDS_ITEMPREPAINT {
                    return Some(CDRF_NOTIFYSUBITEMDRAW);
                }
                if stage == (CDDS_ITEMPREPAINT | CDDS_SUBITEM) {
                    let row = cd.nmcd.dwItemSpec;
                    let Some(&k) = self.req_view.get(row) else {
                        return Some(CDRF_DODEFAULT);
                    };
                    let r = &self.requests.list[k];
                    let (fg, bg) = match cd.iSubItem {
                        1 => match r.kind {
                            devbridge::ReqKind::Read => (DEV_BLUE, DEV_BG),
                            devbridge::ReqKind::Write => (GOLD, 0x2B2410),
                            devbridge::ReqKind::Replay => (GREEN, 0x0C2A1B),
                            devbridge::ReqKind::Blocked => (RED, 0x2D1115),
                            devbridge::ReqKind::File => (MUTED, CARD),
                        },
                        2 => (SOFT, CARD),
                        4 => match r.health() {
                            1 => (GREEN, 0x0C2A1B),
                            2 => (RED, 0x2D1115),
                            _ => (MUTED, CARD),
                        },
                        0 | 5 => (MUTED, CARD),
                        _ => (TEXT, CARD),
                    };
                    cd.clrText = colorref(fg);
                    cd.clrTextBk = colorref(bg);
                    return Some(CDRF_NEWFONT);
                }
                Some(CDRF_DODEFAULT)
            }
            _ => None,
        }
    }

    // ------------------------------------------------------------ the game
    fn attach(&mut self, g: HWND) {
        // SAFETY: the engine's window (another process); every call
        // tolerates a window that has just gone away.
        unsafe {
            if IsWindow(g) == 0 {
                return;
            }
            self.game = Some(g);
            self.game_style = GetWindowLongPtrW(g, GWL_STYLE);
            self.game_ex = GetWindowLongPtrW(g, GWL_EXSTYLE);
            let child = (self.game_style
                & !((WS_POPUP
                    | WS_CAPTION
                    | WS_THICKFRAME
                    | WS_SYSMENU
                    | WS_MAXIMIZEBOX
                    | WS_MINIMIZEBOX) as isize))
                | (WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS) as isize;
            SetWindowLongPtrW(g, GWL_STYLE, child);
            SetParent(g, self.host);
            if GetParent(g) == self.host {
                self.embed = Embed::Embedded;
                logf!("workbench: game embedded as a child window of the center column");
            } else {
                // Windows refused: dock the borderless window over the column
                let popup = (self.game_style & !((WS_CHILD | WS_CAPTION | WS_THICKFRAME) as isize))
                    | (WS_POPUP | WS_VISIBLE) as isize;
                SetWindowLongPtrW(g, GWL_STYLE, popup);
                SetWindowLongPtrW(g, GWLP_HWNDPARENT, self.hwnd as isize);
                self.embed = Embed::Docked;
                logf!("workbench: embedding refused; game window docked over the center column");
            }
        }
        self.place_game();
        self.update_header();
        let gr = self.game_rect();
        logf!(
            "workbench: game area {}x{} at {},{} (aspect {}:{})",
            gr.w,
            gr.h,
            gr.x,
            gr.y,
            self.aspect.0,
            self.aspect.1
        );
        // SAFETY: give the keyboard to the game (input queues are attached now).
        unsafe { SetFocus(g) };
    }

    fn place_game(&self) {
        let Some(g) = self.game else { return };
        let r = self.game_rect();
        // SAFETY: the engine's window; asynchronous so a busy game never
        // blocks the workbench.
        unsafe {
            match self.embed {
                Embed::Embedded => {
                    SetWindowPos(
                        g,
                        std::ptr::null_mut(),
                        0,
                        0,
                        r.w,
                        r.h,
                        SWP_NOZORDER
                            | SWP_NOACTIVATE
                            | SWP_FRAMECHANGED
                            | SWP_SHOWWINDOW
                            | SWP_ASYNCWINDOWPOS,
                    );
                }
                Embed::Docked => {
                    let mut pt = POINT { x: r.x, y: r.y };
                    ClientToScreen(self.hwnd, &mut pt);
                    SetWindowPos(
                        g,
                        std::ptr::null_mut(),
                        pt.x,
                        pt.y,
                        r.w,
                        r.h,
                        SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
                    );
                }
                _ => {}
            }
        }
    }

    /// Every half second: keep the game where it belongs.
    fn tick(&mut self) {
        let Some(g) = self.game else { return };
        // SAFETY: plain queries on the engine's window.
        unsafe {
            if IsWindow(g) == 0 {
                self.game = None;
                if self.embed != Embed::Ended {
                    self.embed = Embed::Ended;
                    self.update_header();
                }
                return;
            }
            let r = self.game_rect();
            let mut wr = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(g, &mut wr);
            let (w, h) = (wr.right - wr.left, wr.bottom - wr.top);
            let style = GetWindowLongPtrW(g, GWL_STYLE);
            let framed = style & (WS_CAPTION | WS_THICKFRAME) as isize != 0;
            if w != r.w || h != r.h || framed {
                if framed && self.embed == Embed::Embedded {
                    SetWindowLongPtrW(
                        g,
                        GWL_STYLE,
                        style & !((WS_CAPTION | WS_THICKFRAME) as isize),
                    );
                }
                self.place_game();
            }
        }
    }

    /// Gives the game window back to the desktop (the workbench closes while
    /// the game still runs).
    fn release_game(&mut self) {
        let Some(g) = self.game.take() else { return };
        // SAFETY: the engine's window, if it still exists.
        unsafe {
            if IsWindow(g) == 0 {
                return;
            }
            if self.embed == Embed::Embedded {
                SetParent(g, std::ptr::null_mut());
            } else {
                SetWindowLongPtrW(g, GWLP_HWNDPARENT, 0);
            }
            SetWindowLongPtrW(g, GWL_STYLE, self.game_style);
            SetWindowLongPtrW(g, GWL_EXSTYLE, self.game_ex);
            let area = super::sys::work_area();
            let (w, h) = (self.aspect.0 as i32, self.aspect.1 as i32);
            SetWindowPos(
                g,
                std::ptr::null_mut(),
                area.x + (area.w - w) / 2,
                area.y + (area.h - h) / 2,
                w,
                h,
                SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
            );
        }
        logf!("workbench: game window given back to the desktop");
    }
}

/// `str::floor_char_boundary` for older compilers.
trait FloorBoundary {
    fn floor_char_boundary_compat(&self, i: usize) -> usize;
}
impl FloorBoundary for String {
    fn floor_char_boundary_compat(&self, mut i: usize) -> usize {
        i = i.min(self.len());
        while i > 0 && !self.is_char_boundary(i) {
            i -= 1;
        }
        i
    }
}
impl FloorBoundary for str {
    fn floor_char_boundary_compat(&self, mut i: usize) -> usize {
        i = i.min(self.len());
        while i > 0 && !self.is_char_boundary(i) {
            i -= 1;
        }
        i
    }
}

// ---------------------------------------------------------------- painting
unsafe fn fill(dc: HDC, r: Rect, rgb: u32) {
    let b = CreateSolidBrush(colorref(rgb));
    let rc = RECT {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    };
    FillRect(dc, &rc, b);
    DeleteObject(b as HGDIOBJ);
}

unsafe fn round(dc: HDC, r: Rect, radius: i32, fill_rgb: u32, border: u32) {
    let b = CreateSolidBrush(colorref(fill_rgb));
    let p = CreatePen(PS_SOLID, 1, colorref(border));
    let ob = SelectObject(dc, b as HGDIOBJ);
    let op = SelectObject(dc, p as HGDIOBJ);
    RoundRect(dc, r.x, r.y, r.right(), r.bottom(), radius, radius);
    SelectObject(dc, ob);
    SelectObject(dc, op);
    DeleteObject(b as HGDIOBJ);
    DeleteObject(p as HGDIOBJ);
}

unsafe fn label(dc: HDC, font: HFONT, s: &str, r: Rect, rgb: u32, align: u32) {
    if s.is_empty() {
        return;
    }
    let mut buf: Vec<u16> = s.encode_utf16().collect();
    let mut rc = RECT {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    };
    let old = SelectObject(dc, font as HGDIOBJ);
    SetBkMode(dc, TRANSPARENT as _);
    SetTextColor(dc, colorref(rgb));
    DrawTextW(
        dc,
        buf.as_mut_ptr(),
        buf.len() as i32,
        &mut rc,
        align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    SelectObject(dc, old);
}

fn paint(hwnd: HWND) {
    let Some((client, cols, fonts)) = with(|w| {
        (
            w.client(),
            w.columns(),
            (w.fonts.title, w.fonts.bold, w.fonts.label),
        )
    }) else {
        return;
    };
    let (conn, game, eval) = HEADER_TEXT.with(|h| h.borrow().clone());
    let connected = conn.contains("connected");
    let eval_on = EVAL_ON.with(|e| e.get());
    // SAFETY: standard paint cycle with an off-screen bitmap.
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let wdc = BeginPaint(hwnd, &mut ps);
        let dc = CreateCompatibleDC(wdc);
        let bmp = CreateCompatibleBitmap(wdc, client.w.max(1), client.h.max(1));
        let old = SelectObject(dc, bmp as HGDIOBJ);
        fill(dc, client, BG);
        // top bar
        fill(dc, Rect::new(0, 0, client.w, TOP - 10), 0x07090F);
        fill(dc, Rect::new(0, TOP - 11, client.w, 1), BORDER);
        round(dc, Rect::new(GUTTER, 12, 6, 24), 3, GREEN, GREEN);
        label(
            dc,
            fonts.0,
            "FRUITCRAFT PC",
            Rect::new(GUTTER + 14, 8, 200, 32),
            TEXT,
            DT_LEFT,
        );
        label(
            dc,
            fonts.2,
            "DEBUG WORKBENCH",
            Rect::new(GUTTER + 160, 8, 200, 32),
            DEV_BLUE,
            DT_LEFT,
        );
        let (l, m, r) = cols;
        // status chips on the right of the bar
        let chip_w = 300;
        let x2 = client.w - GUTTER - chip_w;
        round(dc, Rect::new(x2, 10, chip_w, 28), 14, CARD, BORDER);
        round(
            dc,
            Rect::new(x2 + 12, 20, 8, 8),
            8,
            if connected { GREEN } else { DIM },
            if connected { GREEN } else { DIM },
        );
        label(
            dc,
            fonts.2,
            &conn,
            Rect::new(x2 + 28, 10, chip_w - 36, 28),
            if connected { SOFT } else { MUTED },
            DT_LEFT,
        );
        let x3 = x2 - 10 - 200;
        round(
            dc,
            Rect::new(x3, 10, 200, 28),
            14,
            if eval_on { 0x0C2A1B } else { CARD },
            if eval_on { GREEN } else { BORDER },
        );
        label(
            dc,
            fonts.2,
            &eval,
            Rect::new(x3, 10, 200, 28),
            if eval_on { GREEN } else { MUTED },
            DT_CENTER,
        );
        let x4 = x3 - 10 - 250;
        round(dc, Rect::new(x4, 10, 250, 28), 14, CARD, BORDER);
        label(
            dc,
            fonts.2,
            // Lua eval on = the game locked the whole session read-only
            if eval_on {
                "Server side: read only · locked"
            } else {
                "Server side: read only"
            },
            Rect::new(x4, 10, 250, 28),
            GOLD,
            DT_CENTER,
        );
        // panels
        for (rect, title, sub) in [
            (l, "LUA CONSOLE", "local game process only"),
            (m, "GAME", game.as_str()),
            (r, "INSPECTOR", ""),
        ] {
            round(dc, rect, 14, PANEL, BORDER);
            if !title.is_empty() && rect.x != r.x {
                label(
                    dc,
                    fonts.1,
                    title,
                    Rect::new(rect.x + PAD, rect.y + 4, 140, HEAD - 6),
                    TEXT,
                    DT_LEFT,
                );
                label(
                    dc,
                    fonts.2,
                    sub,
                    Rect::new(
                        rect.x + PAD + 120,
                        rect.y + 4,
                        rect.w - 2 * PAD - 120,
                        HEAD - 6,
                    ),
                    MUTED,
                    DT_RIGHT,
                );
                fill(
                    dc,
                    Rect::new(rect.x + PAD, rect.y + HEAD - 2, 34, 2),
                    if rect.x == m.x { DEV_BLUE } else { GREEN },
                );
            }
        }
        BitBlt(wdc, 0, 0, client.w, client.h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(dc);
        EndPaint(hwnd, &ps);
    }
}

fn draw_button(dis: &DRAWITEMSTRUCT) {
    let id = dis.CtlID as usize;
    let tab = TAB.with(|t| t.get());
    let pressed = dis.itemState & ODS_SELECTED != 0;
    let r = Rect::new(
        dis.rcItem.left,
        dis.rcItem.top,
        dis.rcItem.right - dis.rcItem.left,
        dis.rcItem.bottom - dis.rcItem.top,
    );
    let text = get_text(dis.hwndItem);
    let is_tab = matches!(id, ID_TAB_REQ | ID_TAB_TABLE | ID_TAB_TOOLS);
    let active_tab = is_tab && id - ID_TAB_REQ == tab;
    let primary = id == ID_RUN || id == ID_EVALON;
    let raw = RAW_VIEW.with(|c| c.get());
    let seg_on = (id == ID_REQ_PLAIN && !raw) || (id == ID_REQ_RAW && raw);
    let revealing = id == ID_REQ_REVEAL && REVEAL.with(|c| c.get());
    let (bg, fg, border) = if seg_on {
        (CARD_HOT, TEXT, GREEN)
    } else if revealing {
        (0x2B2410, GOLD, GOLD)
    } else if primary {
        (if pressed { 0x0FA94F } else { GREEN }, ON_GREEN, GREEN)
    } else if active_tab {
        (CARD_HOT, TEXT, GREEN)
    } else if is_tab {
        (PANEL, MUTED, BORDER)
    } else {
        (if pressed { CARD_HOT } else { CARD }, SOFT, BORDER)
    };
    // SAFETY: the button's DC for this paint.
    unsafe {
        fill(dis.hDC, r, PANEL);
        round(dis.hDC, r, 10, bg, border);
        if active_tab {
            fill(
                dis.hDC,
                Rect::new(r.x + 10, r.bottom() - 3, r.w - 20, 3),
                GREEN,
            );
        }
        let font = SendMessageW(dis.hwndItem, 0x0031 /* WM_GETFONT */, 0, 0) as HFONT;
        let align = if !is_tab && !primary && r.w > 220 {
            DT_LEFT
        } else {
            DT_CENTER
        };
        let tr = if align == DT_LEFT {
            Rect::new(r.x + 14, r.y, r.w - 20, r.h)
        } else {
            r
        };
        label(dis.hDC, font, &text, tr, fg, align);
    }
}

// ---------------------------------------------------------------- window procs
unsafe extern "system" fn input_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let parent = GetParent(hwnd);
    let shift = GetKeyState(VK_SHIFT as i32) < 0;
    let comp_open = with(|w| !w.completions.is_empty()).unwrap_or(false);
    match msg {
        WM_KEYDOWN => match wparam {
            VK_RETURN if !shift => {
                if comp_open {
                    PostMessageW(parent, WM_COMPLETE_ACCEPT, 0, 0);
                } else {
                    PostMessageW(parent, WM_COMMAND, ID_RUN, 0);
                }
                return 0;
            }
            VK_TAB => {
                PostMessageW(parent, WM_COMPLETE, 0, 0);
                return 0;
            }
            VK_ESCAPE => {
                PostMessageW(parent, WM_COMPLETE_HIDE, 0, 0);
                return 0;
            }
            VK_UP | VK_DOWN if comp_open => {
                PostMessageW(parent, WM_COMPLETE_MOVE, (wparam == VK_DOWN) as usize, 0);
                return 0;
            }
            VK_UP | VK_DOWN => {
                let text_has_lines =
                    GetWindowTextLengthW(hwnd) > 0 && get_text(hwnd).contains('\n');
                if !text_has_lines {
                    PostMessageW(parent, WM_HISTORY, (wparam == VK_UP) as usize, 0);
                    return 0;
                }
            }
            _ => {}
        },
        WM_CHAR if (wparam == 0x0D && !shift) || wparam == 0x09 || wparam == 0x1B => return 0,
        _ => {}
    }
    let prev = INPUT_PROC.with(|p| p.get());
    // SAFETY: prev is the edit control's original window procedure.
    let proc: windows_sys::Win32::UI::WindowsAndMessaging::WNDPROC = std::mem::transmute(prev);
    CallWindowProcW(proc, hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let dc = wparam as HDC;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(hwnd, &mut rc);
            fill(dc, Rect::new(0, 0, rc.right, rc.bottom), 0x05060B);
            let font = with(|w| w.fonts.label).unwrap_or(std::ptr::null_mut());
            if !font.is_null() {
                label(
                    dc,
                    font,
                    "the game appears here",
                    Rect::new(0, 0, rc.right, rc.bottom),
                    DIM,
                    DT_CENTER,
                );
            }
            1
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            with(|w| w.layout());
            0
        }
        WM_MOVE => {
            with(|w| {
                if w.embed == Embed::Docked {
                    w.place_game()
                }
            });
            0
        }
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER if wparam == TIMER_TICK => {
            with(|w| w.tick());
            0
        }
        WM_BRIDGE => {
            let line = if lparam != 0 {
                *Box::from_raw(lparam as *mut String)
            } else {
                String::new()
            };
            with(|w| match wparam {
                1 => w.on_connected(&line),
                2 => {
                    w.connected = false;
                    w.append_output("— the game disconnected —\r\n");
                    w.update_header();
                }
                _ => w.on_line(&line),
            });
            0
        }
        WM_GAME_WINDOW => {
            with(|w| w.attach(wparam as HWND));
            0
        }
        WM_COMPLETE => {
            with(|w| w.request_completion());
            0
        }
        WM_COMPLETE_ACCEPT => {
            with(|w| w.accept_completion());
            0
        }
        WM_COMPLETE_MOVE => {
            with(|w| w.move_completion(wparam == 1));
            0
        }
        WM_COMPLETE_HIDE => {
            with(|w| w.hide_completions());
            0
        }
        WM_HISTORY => {
            with(|w| w.history_step(wparam == 1));
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            with(|w| w.command(id, code));
            0
        }
        WM_NOTIFY => with(|w| w.notify(lparam))
            .flatten()
            .unwrap_or_else(|| DefWindowProcW(hwnd, msg, wparam, lparam)),
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            draw_button(dis);
            1
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX => {
            let dc = wparam as HDC;
            let ctl = lparam as HWND;
            let is_status =
                with(|w| ctl == w.ctl(ID_T_STATUS) || ctl == w.ctl(ID_TBL_COUNT)).unwrap_or(false);
            SetTextColor(dc, colorref(if is_status { SOFT } else { TEXT }));
            SetBkColor(dc, colorref(if is_status { PANEL } else { CARD }));
            if is_status {
                BRUSH_PANEL.with(|b| b.get()) as LRESULT
            } else {
                BRUSH_BG.with(|b| b.get()) as LRESULT
            }
        }
        WM_CLOSE => {
            with(|w| w.release_game());
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_TICK);
            let gone = WB.with(|w| w.borrow_mut().take());
            if let Some(w) = gone {
                for f in [
                    w.fonts.label,
                    w.fonts.bold,
                    w.fonts.title,
                    w.fonts.mono,
                    w.fonts.small_mono,
                ] {
                    super::gdi::delete_font(f);
                }
                ImageList_Destroy(w.images);
                drop(w.bridge);
            }
            for b in [&BRUSH_PANEL, &BRUSH_BG] {
                let v = b.with(|c| c.replace(0));
                if v != 0 {
                    DeleteObject(v as HGDIOBJ);
                }
            }
            logf!("workbench: closed");
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
