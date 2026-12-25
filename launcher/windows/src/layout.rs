//! Geometry of the launcher window (logical pixels; the window is this size
//! times a scale that fits the screen, see `fit_scale`) and hit testing.
//!
//! Right-to-left like a Persian app: the profiles sidebar is on the right,
//! tabs start at the right, labels sit to the right of their controls and the
//! window buttons are at the top left. The angled green «بازی» button sits at
//! the bottom left, where a right-to-left reading of the window ends.
//!
//! ```text
//!  [x][-]   tabs [درباره][تنظیمات][حساب][خانه]  |   ZHUFYER PLAY (brand)
//!  +---------------------------------------------+------------------+
//!  | home / account card + heroes·cards·manage /  | PROFILES  ۱۲     |
//!  | settings (general · debug) / info            | scrolling rows   |
//!  +---------------------------------------------+                  |
//!  | /بازی/   status            profile summary   |  + پروفایل تازه  |
//!  +---------------------------------------------+------------------+
//! ```
pub use crate::geom::Rect;
use crate::graphics::GraphicsChoice;
use crate::server::ServerChoice;
use crate::settings::{WindowMode, RESOLUTIONS};

pub const WIDTH: i32 = 1000;
pub const HEIGHT: i32 = 640;
pub const TITLE_H: i32 = 52;
pub const SIDEBAR_W: i32 = 248;
pub const MAIN_W: i32 = WIDTH - SIDEBAR_W;
pub const BOTTOM_H: i32 = 92;
pub const BOTTOM_Y: i32 = HEIGHT - BOTTOM_H;
pub const PAD: i32 = 28;
/// How far the brand's angled tags lean.
pub const SKEW: i32 = 10;

/// Window scale for a screen: never bigger than what fits the work area
/// (1024 x 768 with a taskbar still shows the whole launcher), and grown
/// with the display's DPI on high-resolution screens.
pub fn fit_scale(work_w: i32, work_h: i32, dpi: i32) -> f32 {
    let fit = ((work_w as f32 * 0.97) / WIDTH as f32).min((work_h as f32 * 0.97) / HEIGHT as f32);
    let want = (dpi.max(96) as f32 / 96.0).min(2.5);
    let s = want.min(fit).max(0.5);
    (s * 20.0).floor() / 20.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Account,
    Settings,
    Info,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Home, Tab::Account, Tab::Settings, Tab::Info];
    pub fn next(self) -> Tab {
        match self {
            Tab::Home => Tab::Account,
            Tab::Account => Tab::Settings,
            Tab::Settings => Tab::Info,
            Tab::Info => Tab::Home,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccSub {
    Heroes,
    Cards,
    /// The player's and the tribe's buildings, then the resources.
    Buildings,
    Achievements,
    Manage,
}

impl AccSub {
    pub const ALL: [AccSub; 5] = [
        AccSub::Heroes,
        AccSub::Cards,
        AccSub::Buildings,
        AccSub::Achievements,
        AccSub::Manage,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetSub {
    General,
    /// Game window: mode, size, remember.
    Display,
    Debug,
}

impl SetSub {
    pub const ALL: [SetSub; 3] = [SetSub::General, SetSub::Display, SetSub::Debug];
}

/// Something clickable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Close,
    Minimize,
    Tab(Tab),
    /// Profile row by list position (0 = top).
    Profile(usize),
    NewProfile,
    Play,
    AccSub(AccSub),
    SetSub(SetSub),
    Server(ServerChoice),
    Graphics(GraphicsChoice),
    /// Display page: game window mode.
    Mode(WindowMode),
    /// Display page: `RESOLUTIONS[i]`.
    Res(usize),
    /// Display page: the custom size segment / its apply button / remember switch.
    ResCustom,
    ApplySize,
    Remember,
    /// The trash icon of profile row `i`.
    RowDelete(usize),
    /// Profile context menu.
    Menu(MenuItem),
    /// Delete dialog.
    DelConfirm,
    DelCancel,
    DelBackup,
    DelWipe,
    SaveName,
    CopyCode,
    CopyDevice,
    OpenFolder,
    Backup,
    Restore,
    Delete,
    OpenLogs,
    DebugMaster,
    /// `debugcfg::TOGGLES[i]`
    DebugToggle(usize),
    Verbose(u8),
    OpenConsole,
    EditDebugConfig,
    /// Settings: check for updates at start (switch row).
    AutoUpdate,
    /// Info: check for updates now.
    CheckUpdate,
    /// Update dialog buttons.
    UpdateNow,
    UpdateLater,
}

/// Entries of a profile row's context menu (right click).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Rename,
    Backup,
    Delete,
}

impl MenuItem {
    pub const ALL: [MenuItem; 3] = [MenuItem::Rename, MenuItem::Backup, MenuItem::Delete];
}

/// What the window shows (decides what is clickable where).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub tab: Tab,
    pub acc: AccSub,
    pub set: SetSub,
    pub profiles: usize,
    /// Sidebar scroll offset in pixels.
    pub scroll: i32,
    /// The update dialog is open (only its buttons are clickable).
    pub dialog: bool,
    /// The delete dialog is open (only its controls are clickable).
    pub del: bool,
    /// A profile context menu is open at this y (only its entries are clickable).
    pub menu: Option<i32>,
}

// ------------------------------------------------------------------ chrome

pub const TITLE_BAR: Rect = Rect::new(0, 0, WIDTH, TITLE_H);
pub const CLOSE: Rect = Rect::new(0, 0, 48, 42);
pub const MINIMIZE: Rect = Rect::new(48, 0, 48, 42);
/// The ZHUFYER PLAY title in the header (also where the intro logo lands).
pub const BRAND_LOGO: Rect = Rect::new(WIDTH - 18 - 150, 13, 150, 28);
pub const BRAND_SUB: Rect = Rect::new(MAIN_W + 14, 0, SIDEBAR_W - 14 - 150 - 26, TITLE_H);

pub fn tab(t: Tab) -> Rect {
    let i = match t {
        Tab::Home => 0,
        Tab::Account => 1,
        Tab::Settings => 2,
        Tab::Info => 3,
    };
    Rect::new(MAIN_W - 12 - 96 - i * 96, 0, 96, TITLE_H)
}

// ------------------------------------------------------------------ sidebar

pub const SIDEBAR: Rect = Rect::new(MAIN_W, TITLE_H, SIDEBAR_W, HEIGHT - TITLE_H);
pub const SIDEBAR_TAG: Rect = Rect::new(WIDTH - 16 - 108, TITLE_H + 16, 108, 26);
pub const SIDEBAR_COUNT: Rect = Rect::new(MAIN_W + 16, TITLE_H + 16, SIDEBAR_W - 32 - 116, 26);
pub const NEW_PROFILE: Rect = Rect::new(MAIN_W + 12, HEIGHT - 14 - 44, SIDEBAR_W - 24, 44);
/// The scrolling list of profile rows.
pub const LIST: Rect = Rect::new(
    MAIN_W + 8,
    TITLE_H + 54,
    SIDEBAR_W - 16,
    HEIGHT - 14 - 44 - 10 - (TITLE_H + 54),
);
pub const ROW_H: i32 = 52;
pub const ROW_GAP: i32 = 4;

/// Full height of the rows (for scrolling).
pub fn list_height(profiles: usize) -> i32 {
    (profiles as i32 * (ROW_H + ROW_GAP) - ROW_GAP).max(0)
}

pub fn max_scroll(profiles: usize) -> i32 {
    (list_height(profiles) - LIST.h).max(0)
}

/// Row `i` at scroll offset `scroll` (may lie partly outside `LIST`).
pub fn profile_row(i: usize, scroll: i32) -> Rect {
    Rect::new(
        LIST.x + 6,
        LIST.y + i as i32 * (ROW_H + ROW_GAP) - scroll,
        LIST.w - 12,
        ROW_H,
    )
}

/// Scroll offset that brings row `i` fully into view.
pub fn scroll_to_row(i: usize, scroll: i32, profiles: usize) -> i32 {
    let top = i as i32 * (ROW_H + ROW_GAP);
    let s = if top < scroll {
        top
    } else if top + ROW_H > scroll + LIST.h {
        top + ROW_H - LIST.h
    } else {
        scroll
    };
    s.clamp(0, max_scroll(profiles))
}

/// Scroll bar thumb (None when everything fits).
pub fn scroll_thumb(profiles: usize, scroll: i32) -> Option<Rect> {
    let total = list_height(profiles);
    if total <= LIST.h {
        return None;
    }
    let h = (LIST.h * LIST.h / total).max(24);
    let y = LIST.y + (LIST.h - h) * scroll / max_scroll(profiles).max(1);
    Some(Rect::new(LIST.x, y, 3, h))
}

/// Trash icon at the left end of a row (shown on hover / for the selected row).
pub fn row_trash(row: Rect) -> Rect {
    Rect::new(row.x + 4, row.y + (row.h - 30) / 2, 30, 30)
}
/// Width at the left of a row taken by the trash icon.
pub const ROW_TRASH_W: i32 = 36;

pub fn row_avatar(row: Rect) -> Rect {
    Rect::new(row.right() - 10 - 36, row.y + 8, 36, 36)
}

pub fn row_name(row: Rect) -> Rect {
    Rect::new(
        row.x + ROW_TRASH_W,
        row.y + 5,
        row.w - ROW_TRASH_W - 10 - 36 - 10,
        24,
    )
}

pub fn row_sub(row: Rect) -> Rect {
    Rect::new(
        row.x + ROW_TRASH_W,
        row.y + 28,
        row.w - ROW_TRASH_W - 10 - 36 - 10,
        20,
    )
}

/// The profile context menu, next to the row it belongs to (in the main area,
/// left of the sidebar), kept inside the window.
pub const MENU_W: i32 = 210;
pub const MENU_ITEM_H: i32 = 40;
pub fn menu(y: i32) -> Rect {
    let h = MenuItem::ALL.len() as i32 * MENU_ITEM_H + 16;
    let y = y.clamp(TITLE_H + 8, BOTTOM_Y - 8 - h);
    Rect::new(MAIN_W - 10 - MENU_W, y, MENU_W, h)
}
pub fn menu_item(y: i32, i: usize) -> Rect {
    let m = menu(y);
    Rect::new(
        m.x + 8,
        m.y + 8 + i as i32 * MENU_ITEM_H,
        m.w - 16,
        MENU_ITEM_H,
    )
}

// ------------------------------------------------------------------ bottom bar

pub const BOTTOM: Rect = Rect::new(0, BOTTOM_Y, MAIN_W, BOTTOM_H);
pub const PLAY: Rect = Rect::new(PAD, BOTTOM_Y + 16, 232, 60);
pub const SUMMARY_AVATAR: Rect = Rect::new(MAIN_W - PAD - 48, BOTTOM_Y + 18, 48, 48);
const SUM_X: i32 = PAD + 232 + 30;
pub const SUMMARY_NAME: Rect = Rect::new(SUM_X, BOTTOM_Y + 14, MAIN_W - PAD - 48 - 14 - SUM_X, 28);
pub const SUMMARY_LINE: Rect = Rect::new(SUM_X, BOTTOM_Y + 42, MAIN_W - PAD - 48 - 14 - SUM_X, 20);
pub const STATUS: Rect = Rect::new(SUM_X, BOTTOM_Y + 64, MAIN_W - PAD - SUM_X, 20);

// ------------------------------------------------------------------ home

pub const HERO: Rect = Rect::new(0, TITLE_H, MAIN_W, BOTTOM_Y - TITLE_H);
pub const LOGO: Rect = Rect::new(MAIN_W - PAD - 290, TITLE_H + 22, 290, 82);
pub const HOME_TAG: Rect = Rect::new(MAIN_W - PAD - 150, TITLE_H + 118, 150, 26);
pub const HERO_TITLE: Rect = Rect::new(PAD, TITLE_H + 150, MAIN_W - 2 * PAD, 42);
pub const HERO_TEXT: Rect = Rect::new(PAD + 160, TITLE_H + 194, MAIN_W - 2 * PAD - 160, 52);
pub const NEWS_TAG: Rect = Rect::new(MAIN_W - PAD - 170, TITLE_H + 262, 170, 26);
const NEWS_GAP: i32 = 14;
const NEWS_W: i32 = (MAIN_W - 2 * PAD - 2 * NEWS_GAP) / 3;

pub fn news_card(i: usize) -> Rect {
    let x = MAIN_W - PAD - NEWS_W - i as i32 * (NEWS_W + NEWS_GAP);
    Rect::new(x, TITLE_H + 300, NEWS_W, 180)
}

// ------------------------------------------------------------------ account

/// The account card: player name, level, recovery code, achievements.
pub const ACC_CARD: Rect = Rect::new(PAD, TITLE_H + 14, MAIN_W - 2 * PAD, 134);
pub const ACC_AVATAR: Rect = Rect::new(ACC_CARD.x + ACC_CARD.w - 20 - 64, ACC_CARD.y + 18, 64, 64);
const ACC_TEXT_R: i32 = ACC_CARD.x + ACC_CARD.w - 20 - 64 - 16;
/// Left edge of the name / stats column (right of the recovery-code block).
const ACC_TEXT_L: i32 = ACC_CARD.x + 18 + 68 + 214 + 16;
pub const ACC_NAME: Rect = Rect::new(ACC_TEXT_L, ACC_CARD.y + 12, ACC_TEXT_R - ACC_TEXT_L, 34);
pub const ACC_LEVEL: Rect = Rect::new(ACC_TEXT_R - 92, ACC_CARD.y + 52, 92, 24);
pub const ACC_STATS: Rect = Rect::new(
    ACC_TEXT_L,
    ACC_CARD.y + 52,
    ACC_TEXT_R - 92 - 12 - ACC_TEXT_L,
    24,
);
pub const ACC_SYNC: Rect = Rect::new(ACC_TEXT_L, ACC_CARD.y + 80, ACC_TEXT_R - ACC_TEXT_L, 20);
pub const CODE_LABEL: Rect = Rect::new(ACC_CARD.x + 18, ACC_CARD.y + 12, 282, 22);
pub const CODE_BOX: Rect = Rect::new(ACC_CARD.x + 18 + 68, ACC_CARD.y + 40, 214, 38);
pub const COPY_CODE: Rect = Rect::new(ACC_CARD.x + 18, ACC_CARD.y + 40, 60, 38);
pub const ACH_LABEL: Rect = Rect::new(ACC_CARD.right() - 20 - 230, ACC_CARD.y + 104, 230, 22);
pub const ACH_BAR: Rect = Rect::new(
    ACC_CARD.x + 18,
    ACC_CARD.y + 110,
    ACC_CARD.w - 18 - 20 - 230 - 14,
    10,
);

const SUB_W: i32 = 106;
const SUB_STEP: i32 = 112;
pub fn acc_sub(s: AccSub) -> Rect {
    let i = AccSub::ALL.iter().position(|x| *x == s).unwrap_or(0) as i32;
    Rect::new(
        MAIN_W - PAD - SUB_W - i * SUB_STEP,
        TITLE_H + 160,
        SUB_W,
        34,
    )
}

pub const SUB_NOTE: Rect = Rect::new(PAD, TITLE_H + 160, MAIN_W - 2 * PAD - 5 * SUB_STEP - 4, 34);
/// The heroes / cards grid (scrolls).
pub const GRID: Rect = Rect::new(
    PAD,
    TITLE_H + 204,
    MAIN_W - 2 * PAD,
    BOTTOM_Y - 8 - (TITLE_H + 204),
);
pub const TILE_H: i32 = 64;
pub const TILE_GAP: i32 = 10;
pub const TILE_COLS: i32 = 4;
pub const TILE_W: i32 = (GRID.w - (TILE_COLS - 1) * TILE_GAP) / TILE_COLS;
const _: () = assert!(TILE_W > 120);

/// Tile `i` (right-to-left, top-down) at scroll offset `scroll`.
pub fn tile(i: usize, scroll: i32) -> Rect {
    let col = i as i32 % TILE_COLS;
    let row = i as i32 / TILE_COLS;
    Rect::new(
        GRID.right() - TILE_W - col * (TILE_W + TILE_GAP),
        GRID.y + row * (TILE_H + TILE_GAP) - scroll,
        TILE_W,
        TILE_H,
    )
}

pub fn grid_max_scroll(n: usize) -> i32 {
    let rows = (n as i32 + TILE_COLS - 1) / TILE_COLS;
    (rows * (TILE_H + TILE_GAP) - TILE_GAP - GRID.h).max(0)
}

pub fn tile_icon(t: Rect) -> Rect {
    Rect::new(t.right() - 10 - 44, t.y + 10, 44, 44)
}

pub fn tile_name(t: Rect) -> Rect {
    Rect::new(t.x + 8, t.y + 9, t.w - 8 - 10 - 44 - 8, 24)
}

pub fn tile_sub(t: Rect) -> Rect {
    Rect::new(t.x + 8, t.y + 34, t.w - 8 - 10 - 44 - 8, 20)
}

// manage page
const MG_Y: i32 = TITLE_H + 204;
pub const NAME_LABEL: Rect = Rect::new(MAIN_W - PAD - 200, MG_Y, 200, 22);
pub const NAME_BOX: Rect = Rect::new(MAIN_W - PAD - 430, MG_Y + 24, 430, 40);
pub const SAVE_NAME: Rect = Rect::new(MAIN_W - PAD - 430 - 12 - 120, MG_Y + 24, 120, 40);
pub const CARD_DEVICE: Rect = Rect::new(PAD, MG_Y + 76, MAIN_W - 2 * PAD, 56);
pub const CARD_FOLDER: Rect = Rect::new(PAD, MG_Y + 140, MAIN_W - 2 * PAD, 56);
pub const BACKUP: Rect = Rect::new(MAIN_W - PAD - 160, MG_Y + 208, 160, 40);
pub const RESTORE: Rect = Rect::new(MAIN_W - PAD - 160 - 12 - 180, MG_Y + 208, 180, 40);
pub const DELETE: Rect = Rect::new(PAD, MG_Y + 208, 140, 40);

/// Small button at the left end of an account card.
pub fn card_button(card: Rect) -> Rect {
    Rect::new(card.x + 12, card.y + (card.h - 34) / 2, 100, 34)
}

/// Label (top) and value (below) areas of an account card.
pub fn card_label(card: Rect) -> Rect {
    Rect::new(card.x + 124, card.y + 6, card.w - 124 - 16, 22)
}

pub fn card_value(card: Rect) -> Rect {
    Rect::new(card.x + 124, card.y + 28, card.w - 124 - 16, card.h - 32)
}

// ------------------------------------------------------------------ settings

pub const PAGE_TAG: Rect = Rect::new(MAIN_W - PAD - 130, TITLE_H + 20, 130, 26);
pub const PAGE_TITLE: Rect = Rect::new(
    PAD + 390,
    TITLE_H + 14,
    MAIN_W - 2 * PAD - 390 - 130 - 14,
    38,
);

pub fn set_sub(s: SetSub) -> Rect {
    let i = match s {
        SetSub::General => 0,
        SetSub::Display => 1,
        SetSub::Debug => 2,
    };
    Rect::new(PAD + 256 - i * 128, TITLE_H + 18, 120, 32)
}

const SET_ROW_Y: i32 = TITLE_H + 66;
const SET_ROW_H: i32 = 78;

/// Setting rows (general page): 0 server, 1 graphics.
pub fn setting_row(i: usize) -> Rect {
    Rect::new(
        PAD,
        SET_ROW_Y + i as i32 * SET_ROW_H,
        MAIN_W - 2 * PAD,
        SET_ROW_H - 8,
    )
}

pub fn setting_label(row: Rect) -> Rect {
    Rect::new(row.x + 380, row.y + 8, row.w - 380 - 16, 28)
}

pub fn setting_sub(row: Rect) -> Rect {
    Rect::new(row.x + 380, row.y + 36, row.w - 380 - 16, 22)
}

/// Segment `i` of `n` of a row's control (segment 0 is the right-most).
pub fn segment(row: Rect, i: usize, n: usize) -> Rect {
    let total = 340;
    let w = total / n as i32;
    let right = row.x + 16 + total;
    Rect::new(right - (i as i32 + 1) * w, row.y + (row.h - 40) / 2, w, 40)
}

// display page (game window): label at the top right, control below
pub const DISP_MODE: Rect = Rect::new(PAD, TITLE_H + 66, MAIN_W - 2 * PAD, 96);
pub const DISP_RES: Rect = Rect::new(PAD, TITLE_H + 170, MAIN_W - 2 * PAD, 96);
pub const DISP_CUSTOM: Rect = Rect::new(PAD, TITLE_H + 274, MAIN_W - 2 * PAD, 64);
pub const APPLY_SIZE: Rect = Rect::new(PAD + 16, TITLE_H + 274 + 12, 120, 40);
pub const CUSTOM_BOX: Rect = Rect::new(PAD + 16 + 120 + 12, TITLE_H + 274 + 12, 190, 40);
pub const REMEMBER: Rect = Rect::new(PAD, TITLE_H + 346, MAIN_W - 2 * PAD, 58);
pub const REMEMBER_SWITCH: Rect = Rect::new(PAD + 18, TITLE_H + 346 + 15, 58, 28);
pub const DISP_NOTE: Rect = Rect::new(PAD, TITLE_H + 412, MAIN_W - 2 * PAD, 44);

pub fn disp_label(row: Rect) -> Rect {
    Rect::new(row.x + 16, row.y + 8, row.w - 32, 26)
}
pub fn disp_sub(row: Rect) -> Rect {
    Rect::new(row.x + 16, row.y + 32, row.w - 32, 20)
}
/// Segment `i` of `n` across a display row (segment 0 is the right-most).
pub fn disp_segment(row: Rect, i: usize, n: usize) -> Rect {
    let total = row.w - 32;
    let w = total / n as i32;
    let right = row.x + 16 + total;
    Rect::new(right - (i as i32 + 1) * w, row.y + 54, w, 36)
}
/// Modes in segment order (right to left).
pub const MODES: [WindowMode; 3] = WindowMode::ALL;
/// The resolution row: the presets, then «دلخواه».
pub const RES_SEGMENTS: usize = RESOLUTIONS.len() + 1;

// delete dialog
pub const DEL_DLG: Rect = Rect::new(PAD + 60, TITLE_H + 46, MAIN_W - 2 * PAD - 120, 392);
pub const DEL_TAG: Rect = Rect::new(DEL_DLG.x + DEL_DLG.w - 22 - 132, DEL_DLG.y + 20, 132, 26);
pub const DEL_TITLE: Rect = Rect::new(DEL_DLG.x + 22, DEL_DLG.y + 54, DEL_DLG.w - 44, 40);
pub const DEL_TEXT: Rect = Rect::new(DEL_DLG.x + 22, DEL_DLG.y + 98, DEL_DLG.w - 44, 96);
pub const DEL_WIPE: Rect = Rect::new(DEL_DLG.x + 22, DEL_DLG.y + 202, DEL_DLG.w - 44, 46);
pub const DEL_WIPE_BOX: Rect =
    Rect::new(DEL_WIPE.x + DEL_WIPE.w - 14 - 24, DEL_WIPE.y + 11, 24, 24);
pub const DEL_NOTE: Rect = Rect::new(DEL_DLG.x + 22, DEL_DLG.y + 256, DEL_DLG.w - 44, 60);
pub const DEL_CONFIRM: Rect = Rect::new(DEL_DLG.x + DEL_DLG.w - 22 - 170, DEL_DLG.y + 330, 170, 44);
pub const DEL_BACKUP: Rect = Rect::new(
    DEL_DLG.x + DEL_DLG.w - 22 - 170 - 14 - 190,
    DEL_DLG.y + 330,
    190,
    44,
);
pub const DEL_CANCEL: Rect = Rect::new(DEL_DLG.x + 22, DEL_DLG.y + 330, 130, 44);

pub const ABOUT: Rect = Rect::new(PAD + 190, TITLE_H + 228, MAIN_W - 2 * PAD - 190, 38);
pub const OPEN_LOGS: Rect = Rect::new(PAD, TITLE_H + 228, 170, 38);
/// "Check for updates at start" row (switch at its left end).
pub const AUTO_UPDATE: Rect = Rect::new(PAD, TITLE_H + 276, MAIN_W - 2 * PAD, 58);
pub const AUTO_UPDATE_SWITCH: Rect = Rect::new(PAD + 18, TITLE_H + 276 + 15, 58, 28);

// debug page
pub const DBG_MASTER: Rect = Rect::new(PAD, TITLE_H + 66, MAIN_W - 2 * PAD, 62);
pub const DBG_MASTER_SWITCH: Rect = Rect::new(PAD + 18, TITLE_H + 66 + 17, 58, 28);
const DBG_GRID_Y: i32 = TITLE_H + 138;
const DBG_CELL_H: i32 = 54;
const DBG_CELL_GAP: i32 = 8;
const DBG_CELL_W: i32 = (MAIN_W - 2 * PAD - 2 * DBG_CELL_GAP) / 3;

/// Toggle cell `i` of the 3 x 3 grid (right-to-left).
pub fn debug_cell(i: usize) -> Rect {
    let col = i as i32 % 3;
    let row = i as i32 / 3;
    Rect::new(
        MAIN_W - PAD - DBG_CELL_W - col * (DBG_CELL_W + DBG_CELL_GAP),
        DBG_GRID_Y + row * (DBG_CELL_H + DBG_CELL_GAP),
        DBG_CELL_W,
        DBG_CELL_H,
    )
}

pub fn debug_switch(cell: Rect) -> Rect {
    Rect::new(cell.x + 12, cell.y + (cell.h - 24) / 2, 46, 24)
}

pub const DBG_VERBOSE: Rect = Rect::new(PAD, TITLE_H + 328, MAIN_W - 2 * PAD, 54);

pub fn verbose_segment(i: u8) -> Rect {
    let w = 64;
    let right = DBG_VERBOSE.x + 14 + 4 * w;
    Rect::new(right - (i as i32 + 1) * w, DBG_VERBOSE.y + 9, w, 36)
}

pub const OPEN_CONSOLE: Rect = Rect::new(MAIN_W - PAD - 190, TITLE_H + 396, 190, 40);
pub const EDIT_DEBUG: Rect = Rect::new(MAIN_W - PAD - 190 - 12 - 190, TITLE_H + 396, 190, 40);
pub const DBG_OPEN_LOGS: Rect = Rect::new(PAD, TITLE_H + 396, 170, 40);
pub const DBG_NOTE: Rect = Rect::new(PAD, TITLE_H + 446, MAIN_W - 2 * PAD, 44);

// ------------------------------------------------------------------ info

pub const INFO_PUBLISHER: Rect = Rect::new(MAIN_W - PAD - 340, TITLE_H + 66, 340, 156);
pub const INFO_DEVELOPER: Rect = Rect::new(PAD, TITLE_H + 66, 340, 156);

pub fn info_logo(card: Rect) -> Rect {
    Rect::new(card.x + 20, card.y + 46, card.w - 40, 60)
}

pub fn info_role(card: Rect) -> Rect {
    Rect::new(card.x + 20, card.y + 12, card.w - 40, 24)
}

pub fn info_tag(card: Rect) -> Rect {
    Rect::new(card.right() - 20 - 100, card.y + 116, 100, 24)
}

pub fn info_note(card: Rect) -> Rect {
    Rect::new(card.x + 20, card.y + 116, card.w - 20 - 100 - 30, 24)
}

pub const INFO_VERSIONS: Rect = Rect::new(PAD, TITLE_H + 234, MAIN_W - 2 * PAD, 250);
/// "Check for updates" in the version card's header (left end).
pub const CHECK_UPDATE: Rect = Rect::new(PAD + 20, TITLE_H + 234 + 8, 200, 32);
/// Update state next to it.
pub const CHECK_UPDATE_NOTE: Rect = Rect::new(PAD + 20 + 200 + 14, TITLE_H + 234 + 12, 250, 24);

// ------------------------------------------------------------------ update dialog

pub const UPD_DLG: Rect = Rect::new(PAD + 30, TITLE_H + 36, MAIN_W - 2 * PAD - 60, 404);
pub const UPD_TAG: Rect = Rect::new(UPD_DLG.x + UPD_DLG.w - 22 - 132, UPD_DLG.y + 20, 132, 26);
pub const UPD_TITLE: Rect = Rect::new(UPD_DLG.x + 22, UPD_DLG.y + 54, UPD_DLG.w - 44, 40);
pub const UPD_SUB: Rect = Rect::new(UPD_DLG.x + 22, UPD_DLG.y + 94, UPD_DLG.w - 44, 22);
pub const UPD_NOTES: Rect = Rect::new(UPD_DLG.x + 22, UPD_DLG.y + 124, UPD_DLG.w - 44, 150);
pub const UPD_BAR: Rect = Rect::new(UPD_DLG.x + 22, UPD_DLG.y + 288, UPD_DLG.w - 44, 10);
pub const UPD_STATUS: Rect = Rect::new(UPD_DLG.x + 22, UPD_DLG.y + 302, UPD_DLG.w - 44, 40);
pub const UPD_NOW: Rect = Rect::new(UPD_DLG.x + UPD_DLG.w - 22 - 200, UPD_DLG.y + 346, 200, 44);
pub const UPD_LATER: Rect = Rect::new(
    UPD_DLG.x + UPD_DLG.w - 22 - 200 - 14 - 150,
    UPD_DLG.y + 346,
    150,
    44,
);

/// Line `i` of the notes box.
pub fn upd_note_line(i: usize) -> Rect {
    Rect::new(
        UPD_NOTES.x + 16,
        UPD_NOTES.y + 34 + i as i32 * 22,
        UPD_NOTES.w - 32,
        22,
    )
}
pub const UPD_NOTE_LINES: usize = 5;

/// Line `i` of the version card.
pub fn info_line(i: usize) -> Rect {
    Rect::new(
        INFO_VERSIONS.x + 20,
        INFO_VERSIONS.y + 44 + i as i32 * 28,
        INFO_VERSIONS.w - 40,
        28,
    )
}

pub const SERVERS: [ServerChoice; 3] =
    [ServerChoice::Iran, ServerChoice::Auto, ServerChoice::Global];
pub const GRAPHICS: [GraphicsChoice; 2] = [GraphicsChoice::Auto, GraphicsChoice::Software];

/// Everything clickable in a view, with its rectangle (rows scrolled out of
/// the list are not clickable).
pub fn hits(v: &View) -> Vec<(Hit, Rect)> {
    let mut out = vec![(Hit::Close, CLOSE), (Hit::Minimize, MINIMIZE)];
    if v.dialog {
        out.push((Hit::UpdateNow, UPD_NOW));
        out.push((Hit::UpdateLater, UPD_LATER));
        return out;
    }
    if v.del {
        out.push((Hit::DelConfirm, DEL_CONFIRM));
        out.push((Hit::DelBackup, DEL_BACKUP));
        out.push((Hit::DelCancel, DEL_CANCEL));
        out.push((Hit::DelWipe, DEL_WIPE));
        return out;
    }
    if let Some(y) = v.menu {
        for (i, m) in MenuItem::ALL.iter().enumerate() {
            out.push((Hit::Menu(*m), menu_item(y, i)));
        }
        return out;
    }
    out.extend([(Hit::Play, PLAY), (Hit::NewProfile, NEW_PROFILE)]);
    for t in Tab::ALL {
        out.push((Hit::Tab(t), tab(t)));
    }
    for i in 0..v.profiles {
        let r = profile_row(i, v.scroll);
        if r.bottom() <= LIST.y || r.y >= LIST.bottom() {
            continue;
        }
        // clip to the list
        let top = r.y.max(LIST.y);
        let bottom = r.bottom().min(LIST.bottom());
        let t = row_trash(r);
        if t.y >= LIST.y && t.bottom() <= LIST.bottom() {
            out.push((Hit::RowDelete(i), t));
        }
        out.push((
            Hit::Profile(i),
            Rect::new(r.x + ROW_TRASH_W, top, r.w - ROW_TRASH_W, bottom - top),
        ));
    }
    match v.tab {
        Tab::Home => {}
        Tab::Info => out.push((Hit::CheckUpdate, CHECK_UPDATE)),
        Tab::Account => {
            out.push((Hit::CopyCode, COPY_CODE));
            for s in AccSub::ALL {
                out.push((Hit::AccSub(s), acc_sub(s)));
            }
            if v.acc == AccSub::Manage {
                out.push((Hit::SaveName, SAVE_NAME));
                out.push((Hit::CopyDevice, card_button(CARD_DEVICE)));
                out.push((Hit::OpenFolder, card_button(CARD_FOLDER)));
                out.push((Hit::Backup, BACKUP));
                out.push((Hit::Restore, RESTORE));
                out.push((Hit::Delete, DELETE));
            }
        }
        Tab::Settings => {
            for s in SetSub::ALL {
                out.push((Hit::SetSub(s), set_sub(s)));
            }
            match v.set {
                SetSub::General => {
                    for (i, s) in SERVERS.iter().enumerate() {
                        out.push((Hit::Server(*s), segment(setting_row(0), i, SERVERS.len())));
                    }
                    for (i, g) in GRAPHICS.iter().enumerate() {
                        out.push((
                            Hit::Graphics(*g),
                            segment(setting_row(1), i, GRAPHICS.len()),
                        ));
                    }
                    out.push((Hit::OpenLogs, OPEN_LOGS));
                    out.push((Hit::AutoUpdate, AUTO_UPDATE));
                }
                SetSub::Display => {
                    for (i, m) in MODES.iter().enumerate() {
                        out.push((Hit::Mode(*m), disp_segment(DISP_MODE, i, MODES.len())));
                    }
                    for i in 0..RESOLUTIONS.len() {
                        out.push((Hit::Res(i), disp_segment(DISP_RES, i, RES_SEGMENTS)));
                    }
                    out.push((
                        Hit::ResCustom,
                        disp_segment(DISP_RES, RESOLUTIONS.len(), RES_SEGMENTS),
                    ));
                    out.push((Hit::ApplySize, APPLY_SIZE));
                    out.push((Hit::Remember, REMEMBER));
                }
                SetSub::Debug => {
                    out.push((Hit::DebugMaster, DBG_MASTER));
                    for i in 0..crate::debugcfg::TOGGLES.len() {
                        out.push((Hit::DebugToggle(i), debug_cell(i)));
                    }
                    for i in 0..4u8 {
                        out.push((Hit::Verbose(i), verbose_segment(i)));
                    }
                    out.push((Hit::OpenConsole, OPEN_CONSOLE));
                    out.push((Hit::EditDebugConfig, EDIT_DEBUG));
                    out.push((Hit::OpenLogs, DBG_OPEN_LOGS));
                }
            }
        }
    }
    out
}

pub fn hit_test(x: i32, y: i32, v: &View) -> Option<Hit> {
    hits(v)
        .into_iter()
        .find(|(_, r)| r.contains(x, y))
        .map(|(h, _)| h)
}

/// The title bar drags the window (except where something is clickable).
pub fn is_caption(x: i32, y: i32) -> bool {
    TITLE_BAR.contains(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(r: Rect) -> bool {
        r.x >= 0 && r.y >= 0 && r.right() <= WIDTH && r.bottom() <= HEIGHT && r.w > 0 && r.h > 0
    }

    fn views() -> Vec<View> {
        let mut v = Vec::new();
        for tab in Tab::ALL {
            for acc in AccSub::ALL {
                for set in SetSub::ALL {
                    for (profiles, scroll) in [(1, 0), (40, 0), (40, max_scroll(40))] {
                        for (dialog, del, menu) in [
                            (false, false, None),
                            (true, false, None),
                            (false, true, None),
                            (false, false, Some(0)),
                            (false, false, Some(400)),
                            (false, false, Some(900)),
                        ] {
                            v.push(View {
                                tab,
                                acc,
                                set,
                                profiles,
                                scroll,
                                dialog,
                                del,
                                menu,
                            });
                        }
                    }
                }
            }
        }
        v
    }

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        for v in views() {
            let hs = hits(&v);
            for (i, (h, r)) in hs.iter().enumerate() {
                assert!(inside(*r), "{h:?} {r:?} outside the window");
                for (h2, r2) in &hs[i + 1..] {
                    assert!(!r.overlaps(r2), "{v:?}: {h:?} {r:?} overlaps {h2:?} {r2:?}");
                }
            }
        }
        // the main panels stay above the bottom bar and left of the sidebar
        for r in [
            news_card(0),
            news_card(2),
            ACC_CARD,
            GRID,
            BACKUP,
            DELETE,
            setting_row(3),
            ABOUT,
            DBG_NOTE,
            debug_cell(8),
            INFO_VERSIONS,
            info_line(5),
            CARD_FOLDER,
            AUTO_UPDATE,
            UPD_DLG,
            UPD_NOW,
            upd_note_line(UPD_NOTE_LINES - 1),
            DISP_NOTE,
            REMEMBER,
            DEL_DLG,
            DEL_CANCEL,
            menu(0),
            menu(9999),
        ] {
            assert!(r.bottom() <= BOTTOM_Y, "{r:?} runs into the bottom bar");
            assert!(
                r.x >= 0 && r.right() <= MAIN_W,
                "{r:?} runs into the sidebar"
            );
        }
        assert!(LIST.bottom() < NEW_PROFILE.y);
        // the footnote sits in the last 34 px of the card
        assert!(info_line(5).bottom() <= INFO_VERSIONS.bottom() - 34);
        // the update dialog: notes inside their box, buttons inside the dialog
        assert!(upd_note_line(UPD_NOTE_LINES - 1).bottom() <= UPD_NOTES.bottom());
        assert!(UPD_NOW.bottom() <= UPD_DLG.bottom() && UPD_LATER.x > UPD_DLG.x);
        assert!(UPD_STATUS.bottom() <= UPD_NOW.y);
        assert!(ABOUT.bottom() <= AUTO_UPDATE.y && OPEN_LOGS.bottom() <= AUTO_UPDATE.y);
        assert!(CHECK_UPDATE.bottom() <= info_line(0).y);
        // the delete dialog: everything inside, in order
        for r in [
            DEL_TAG,
            DEL_TITLE,
            DEL_TEXT,
            DEL_WIPE,
            DEL_NOTE,
            DEL_CONFIRM,
            DEL_BACKUP,
        ] {
            assert!(
                r.x >= DEL_DLG.x && r.right() <= DEL_DLG.right() && r.bottom() <= DEL_DLG.bottom(),
                "{r:?}"
            );
        }
        assert!(DEL_TEXT.bottom() <= DEL_WIPE.y && DEL_NOTE.bottom() <= DEL_CONFIRM.y);
        assert!(DEL_CANCEL.right() < DEL_BACKUP.x && DEL_BACKUP.right() < DEL_CONFIRM.x);
        // display page rows do not overlap and the custom box sits in its row
        assert!(DISP_MODE.bottom() < DISP_RES.y && DISP_RES.bottom() < DISP_CUSTOM.y);
        assert!(DISP_CUSTOM.bottom() < REMEMBER.y && REMEMBER.bottom() <= DISP_NOTE.y);
        assert!(CUSTOM_BOX.bottom() <= DISP_CUSTOM.bottom() && APPLY_SIZE.right() < CUSTOM_BOX.x);
        // sub tabs leave room for the note
        assert!(SUB_NOTE.w >= 100 && SUB_NOTE.right() < acc_sub(AccSub::Manage).x);
        assert!(set_sub(SetSub::General).right() < PAGE_TITLE.x);
    }

    #[test]
    fn right_to_left_order() {
        assert!(tab(Tab::Home).x > tab(Tab::Account).x);
        assert!(tab(Tab::Settings).x > tab(Tab::Info).x);
        assert!(news_card(0).x > news_card(1).x);
        assert!(tile(0, 0).x > tile(1, 0).x);
        assert!(acc_sub(AccSub::Heroes).x > acc_sub(AccSub::Cards).x);
        let row = setting_row(0);
        assert!(segment(row, 0, 3).x > segment(row, 1, 3).x);
    }

    #[test]
    fn scrolling_profiles() {
        let n = 30;
        assert!(max_scroll(n) > 0);
        assert_eq!(max_scroll(3), 0);
        assert_eq!(scroll_thumb(3, 0), None);
        let v = View {
            tab: Tab::Home,
            acc: AccSub::Heroes,
            set: SetSub::General,
            profiles: n,
            scroll: 0,
            dialog: false,
            del: false,
            menu: None,
        };
        // the last row is not clickable before scrolling there
        let last = profile_row(n - 1, 0);
        assert_eq!(hit_test(last.x + 4, last.y + 4, &v), None);
        let s = scroll_to_row(n - 1, 0, n);
        assert_eq!(s, max_scroll(n));
        let v2 = View { scroll: s, ..v };
        let last = profile_row(n - 1, s);
        assert!(last.bottom() <= LIST.bottom());
        assert_eq!(
            hit_test(last.right() - 4, last.y + 4, &v2),
            Some(Hit::Profile(n - 1))
        );
        let thumb = scroll_thumb(n, s).unwrap();
        assert_eq!(thumb.bottom(), LIST.bottom());
        assert_eq!(scroll_to_row(0, s, n), 0);
    }

    #[test]
    fn hit_testing() {
        let v = View {
            tab: Tab::Settings,
            acc: AccSub::Heroes,
            set: SetSub::General,
            profiles: 1,
            scroll: 0,
            dialog: false,
            del: false,
            menu: None,
        };
        assert_eq!(hit_test(PLAY.x + 1, PLAY.y + 1, &v), Some(Hit::Play));
        let s = segment(setting_row(0), 2, 3);
        assert_eq!(
            hit_test(s.x + 3, s.y + 3, &v),
            Some(Hit::Server(ServerChoice::Global))
        );
        let home = View {
            tab: Tab::Home,
            ..v
        };
        assert_eq!(hit_test(s.x + 3, s.y + 3, &home), None);
        let dbg = View {
            set: SetSub::Debug,
            ..v
        };
        let c = debug_cell(4);
        assert_eq!(hit_test(c.x + 3, c.y + 3, &dbg), Some(Hit::DebugToggle(4)));
        assert!(is_caption(400, 10));
        let dlg = View { dialog: true, ..v };
        assert_eq!(hit_test(PLAY.x + 1, PLAY.y + 1, &dlg), None);
        assert_eq!(
            hit_test(UPD_NOW.x + 3, UPD_NOW.y + 3, &dlg),
            Some(Hit::UpdateNow)
        );
        assert_eq!(Tab::Info.next(), Tab::Home);
        // delete dialog / context menu take every click
        let del = View { del: true, ..v };
        assert_eq!(hit_test(PLAY.x + 1, PLAY.y + 1, &del), None);
        assert_eq!(
            hit_test(DEL_CONFIRM.x + 3, DEL_CONFIRM.y + 3, &del),
            Some(Hit::DelConfirm)
        );
        let m = View {
            menu: Some(200),
            ..v
        };
        let it = menu_item(200, 2);
        assert_eq!(
            hit_test(it.x + 3, it.y + 3, &m),
            Some(Hit::Menu(MenuItem::Delete))
        );
        assert_eq!(hit_test(PLAY.x + 1, PLAY.y + 1, &m), None);
        // the trash icon of a row
        let r = profile_row(0, 0);
        let t = row_trash(r);
        assert_eq!(hit_test(t.x + 2, t.y + 2, &v), Some(Hit::RowDelete(0)));
        assert_eq!(hit_test(r.right() - 3, r.y + 3, &v), Some(Hit::Profile(0)));
        let disp = View {
            set: SetSub::Display,
            ..v
        };
        let c = disp_segment(DISP_RES, 1, RES_SEGMENTS);
        assert_eq!(hit_test(c.x + 3, c.y + 3, &disp), Some(Hit::Res(1)));
    }

    #[test]
    fn scale_fits_small_screens() {
        // 1024 x 768 with a 40 px taskbar
        let s = fit_scale(1024, 728, 96);
        assert!(
            (WIDTH as f32 * s) <= 1024.0 && (HEIGHT as f32 * s) <= 728.0,
            "{s}"
        );
        assert!(s >= 0.95);
        // 800 x 600 still shows everything, smaller
        let s = fit_scale(800, 560, 96);
        assert!((WIDTH as f32 * s) <= 800.0 && (HEIGHT as f32 * s) <= 560.0);
        // 4K at 150 %
        assert_eq!(fit_scale(3840, 2100, 144), 1.5);
        assert_eq!(fit_scale(1920, 1040, 96), 1.0);
    }
}
