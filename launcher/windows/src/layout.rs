//! Geometry of the launcher window (client pixels) and hit testing.
//!
//! Right-to-left like a Persian app: the profiles sidebar is on the right,
//! the tabs start at the right, labels sit to the right of their controls
//! and the window buttons are at the top left. The big «بازی» button sits at
//! the bottom left, where a right-to-left reading of the window ends.
//!
//! ```text
//!  [x][-]          tabs  [تنظیمات][حساب][خانه] |  فروت‌کرفت PC (brand)
//!  +---------------------------------------------+------------------+
//!  | hero art, logo, headline, news cards        |  پروفایل‌ها       |
//!  |   (or: account panel / settings panel)      |  profile rows    |
//!  +---------------------------------------------+                  |
//!  | [   بازی   ]   status        profile summary |  + پروفایل تازه  |
//!  +---------------------------------------------+------------------+
//! ```
pub use crate::geom::Rect;
use crate::graphics::GraphicsChoice;
use crate::server::ServerChoice;
use crate::settings::{WindowMode, MAX_PROFILES, WINDOW_SCALES};

pub const WIDTH: i32 = 1160;
pub const HEIGHT: i32 = 680;
pub const TITLE_H: i32 = 48;
pub const SIDEBAR_W: i32 = 272;
pub const MAIN_W: i32 = WIDTH - SIDEBAR_W;
pub const BOTTOM_H: i32 = 112;
pub const BOTTOM_Y: i32 = HEIGHT - BOTTOM_H;
const PAD: i32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Account,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Home, Tab::Account, Tab::Settings];
    pub fn next(self) -> Tab {
        match self {
            Tab::Home => Tab::Account,
            Tab::Account => Tab::Settings,
            Tab::Settings => Tab::Home,
        }
    }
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
    Server(ServerChoice),
    Graphics(GraphicsChoice),
    Window(WindowMode),
    Scale(u32),
    SaveName,
    CopyCode,
    CopyDevice,
    OpenFolder,
    Backup,
    Restore,
    Delete,
    OpenLogs,
}

// ------------------------------------------------------------------ chrome

pub const TITLE_BAR: Rect = Rect::new(0, 0, WIDTH, TITLE_H);
pub const CLOSE: Rect = Rect::new(0, 0, 50, 40);
pub const MINIMIZE: Rect = Rect::new(50, 0, 50, 40);
pub const BRAND: Rect = Rect::new(MAIN_W, 0, SIDEBAR_W, TITLE_H);
pub const BRAND_ICON: Rect = Rect::new(WIDTH - 20 - 28, 10, 28, 28);

pub fn tab(t: Tab) -> Rect {
    let i = match t {
        Tab::Home => 0,
        Tab::Account => 1,
        Tab::Settings => 2,
    };
    Rect::new(MAIN_W - 24 - 100 - i * 100, 0, 100, TITLE_H)
}

// ------------------------------------------------------------------ sidebar

pub const SIDEBAR: Rect = Rect::new(MAIN_W, TITLE_H, SIDEBAR_W, HEIGHT - TITLE_H);
pub const SIDEBAR_HEADER: Rect = Rect::new(MAIN_W + 20, TITLE_H + 14, SIDEBAR_W - 40, 30);
const ROW_Y: i32 = TITLE_H + 56;
const ROW_H: i32 = 56;
const ROW_GAP: i32 = 4;

pub fn profile_row(i: usize) -> Rect {
    Rect::new(
        MAIN_W + 12,
        ROW_Y + i as i32 * (ROW_H + ROW_GAP),
        SIDEBAR_W - 24,
        ROW_H,
    )
}

pub fn row_avatar(row: Rect) -> Rect {
    Rect::new(row.right() - 12 - 38, row.y + 9, 38, 38)
}

pub fn row_name(row: Rect) -> Rect {
    Rect::new(row.x + 10, row.y + 7, row.w - 10 - 12 - 38 - 12, 24)
}

pub fn row_sub(row: Rect) -> Rect {
    Rect::new(row.x + 10, row.y + 30, row.w - 10 - 12 - 38 - 12, 20)
}

pub const NEW_PROFILE: Rect = Rect::new(MAIN_W + 12, HEIGHT - 16 - 46, SIDEBAR_W - 24, 46);

// ------------------------------------------------------------------ bottom bar

pub const BOTTOM: Rect = Rect::new(0, BOTTOM_Y, MAIN_W, BOTTOM_H);
pub const PLAY: Rect = Rect::new(PAD, BOTTOM_Y + 20, 250, 72);
pub const SUMMARY_AVATAR: Rect = Rect::new(MAIN_W - PAD - 52, BOTTOM_Y + 22, 52, 52);
pub const SUMMARY_NAME: Rect = Rect::new(320, BOTTOM_Y + 18, MAIN_W - PAD - 52 - 16 - 320, 30);
pub const SUMMARY_LINE: Rect = Rect::new(320, BOTTOM_Y + 50, MAIN_W - PAD - 52 - 16 - 320, 22);
pub const STATUS: Rect = Rect::new(320, BOTTOM_Y + 76, MAIN_W - PAD - 320, 22);

// ------------------------------------------------------------------ home

pub const HERO: Rect = Rect::new(0, TITLE_H, MAIN_W, BOTTOM_Y - TITLE_H);
pub const LOGO: Rect = Rect::new(MAIN_W - PAD - 330, TITLE_H + 34, 330, 92);
pub const HERO_TITLE: Rect = Rect::new(PAD, TITLE_H + 140, MAIN_W - 2 * PAD, 46);
pub const HERO_TEXT: Rect = Rect::new(PAD + 200, TITLE_H + 188, MAIN_W - 2 * PAD - 200, 56);
pub const NEWS_TAG: Rect = Rect::new(PAD, TITLE_H + 290, MAIN_W - 2 * PAD, 24);
const NEWS_GAP: i32 = 16;
const NEWS_W: i32 = (MAIN_W - 2 * PAD - 2 * NEWS_GAP) / 3;

pub fn news_card(i: usize) -> Rect {
    let x = MAIN_W - PAD - NEWS_W - i as i32 * (NEWS_W + NEWS_GAP);
    Rect::new(x, TITLE_H + 322, NEWS_W, 162)
}

// ------------------------------------------------------------------ account

pub const ACC_TITLE: Rect = Rect::new(PAD, TITLE_H + 24, MAIN_W - 2 * PAD, 40);
pub const ACC_SUB: Rect = Rect::new(PAD, TITLE_H + 64, MAIN_W - 2 * PAD, 24);
pub const NAME_LABEL: Rect = Rect::new(MAIN_W - PAD - 220, TITLE_H + 104, 220, 24);
pub const NAME_BOX: Rect = Rect::new(MAIN_W - PAD - 470, TITLE_H + 130, 470, 42);
pub const SAVE_NAME: Rect = Rect::new(MAIN_W - PAD - 470 - 12 - 130, TITLE_H + 130, 130, 42);
pub const CARD_CODE: Rect = Rect::new(PAD, TITLE_H + 190, MAIN_W - 2 * PAD, 84);
pub const CARD_DEVICE: Rect = Rect::new(PAD, TITLE_H + 284, MAIN_W - 2 * PAD, 66);
pub const CARD_FOLDER: Rect = Rect::new(PAD, TITLE_H + 360, MAIN_W - 2 * PAD, 66);

/// Small button at the left end of an account card.
pub fn card_button(card: Rect) -> Rect {
    Rect::new(card.x + 14, card.y + (card.h - 38) / 2, 110, 38)
}

/// Label (top) and value (below) areas of an account card.
pub fn card_label(card: Rect) -> Rect {
    Rect::new(card.x + 140, card.y + 8, card.w - 140 - 18, 24)
}

pub fn card_value(card: Rect) -> Rect {
    Rect::new(card.x + 140, card.y + 32, card.w - 140 - 18, card.h - 40)
}

pub const BACKUP: Rect = Rect::new(MAIN_W - PAD - 170, TITLE_H + 444, 170, 44);
pub const RESTORE: Rect = Rect::new(MAIN_W - PAD - 170 - 12 - 190, TITLE_H + 444, 190, 44);
pub const DELETE: Rect = Rect::new(PAD, TITLE_H + 444, 150, 44);

// ------------------------------------------------------------------ settings

pub const SET_TITLE: Rect = Rect::new(PAD, TITLE_H + 24, MAIN_W - 2 * PAD, 40);
const SET_ROW_Y: i32 = TITLE_H + 82;
const SET_ROW_H: i32 = 84;

/// Setting rows: 0 server, 1 graphics, 2 window mode, 3 window size.
pub fn setting_row(i: usize) -> Rect {
    Rect::new(
        PAD,
        SET_ROW_Y + i as i32 * SET_ROW_H,
        MAIN_W - 2 * PAD,
        SET_ROW_H - 8,
    )
}

pub fn setting_label(row: Rect) -> Rect {
    Rect::new(row.x + 420, row.y + 10, row.w - 420 - 16, 28)
}

pub fn setting_sub(row: Rect) -> Rect {
    Rect::new(row.x + 420, row.y + 38, row.w - 420 - 16, 22)
}

/// Segment `i` of `n` of a row's control (segment 0 is the right-most).
pub fn segment(row: Rect, i: usize, n: usize) -> Rect {
    let total = 380;
    let w = total / n as i32;
    let right = row.x + 16 + total;
    Rect::new(right - (i as i32 + 1) * w, row.y + (row.h - 42) / 2, w, 42)
}

pub const ABOUT: Rect = Rect::new(PAD, TITLE_H + 430, MAIN_W - 2 * PAD, 24);
pub const OPEN_LOGS: Rect = Rect::new(PAD, TITLE_H + 462, 170, 40);

pub const SERVERS: [ServerChoice; 3] =
    [ServerChoice::Iran, ServerChoice::Auto, ServerChoice::Global];
pub const GRAPHICS: [GraphicsChoice; 2] = [GraphicsChoice::Auto, GraphicsChoice::Software];
pub const WINDOWS: [WindowMode; 2] = [WindowMode::Fullscreen, WindowMode::Windowed];

/// Everything clickable on a tab, with its rectangle.
pub fn hits(tab: Tab, profiles: usize, can_create: bool) -> Vec<(Hit, Rect)> {
    let mut v = vec![
        (Hit::Close, CLOSE),
        (Hit::Minimize, MINIMIZE),
        (Hit::Play, PLAY),
    ];
    for t in Tab::ALL {
        v.push((Hit::Tab(t), self::tab(t)));
    }
    for i in 0..profiles.min(MAX_PROFILES) {
        v.push((Hit::Profile(i), profile_row(i)));
    }
    if can_create {
        v.push((Hit::NewProfile, NEW_PROFILE));
    }
    match tab {
        Tab::Home => {}
        Tab::Account => {
            v.push((Hit::SaveName, SAVE_NAME));
            v.push((Hit::CopyCode, card_button(CARD_CODE)));
            v.push((Hit::CopyDevice, card_button(CARD_DEVICE)));
            v.push((Hit::OpenFolder, card_button(CARD_FOLDER)));
            v.push((Hit::Backup, BACKUP));
            v.push((Hit::Restore, RESTORE));
            v.push((Hit::Delete, DELETE));
        }
        Tab::Settings => {
            for (i, s) in SERVERS.iter().enumerate() {
                v.push((Hit::Server(*s), segment(setting_row(0), i, SERVERS.len())));
            }
            for (i, g) in GRAPHICS.iter().enumerate() {
                v.push((
                    Hit::Graphics(*g),
                    segment(setting_row(1), i, GRAPHICS.len()),
                ));
            }
            for (i, w) in WINDOWS.iter().enumerate() {
                v.push((Hit::Window(*w), segment(setting_row(2), i, WINDOWS.len())));
            }
            for (i, s) in WINDOW_SCALES.iter().enumerate() {
                v.push((
                    Hit::Scale(*s),
                    segment(setting_row(3), i, WINDOW_SCALES.len()),
                ));
            }
            v.push((Hit::OpenLogs, OPEN_LOGS));
        }
    }
    v
}

pub fn hit_test(x: i32, y: i32, tab: Tab, profiles: usize, can_create: bool) -> Option<Hit> {
    hits(tab, profiles, can_create)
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

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        for tab in Tab::ALL {
            let hs = hits(tab, MAX_PROFILES, true);
            for (i, (h, r)) in hs.iter().enumerate() {
                assert!(inside(*r), "{h:?} {r:?} outside the window");
                for (h2, r2) in &hs[i + 1..] {
                    assert!(!r.overlaps(r2), "{h:?} {r:?} overlaps {h2:?} {r2:?}");
                }
            }
        }
        // the sidebar rows end above the «new profile» button
        assert!(profile_row(MAX_PROFILES - 1).bottom() < NEW_PROFILE.y);
        // the main panels stay above the bottom bar
        for r in [
            news_card(0),
            BACKUP,
            DELETE,
            OPEN_LOGS,
            setting_row(3),
            CARD_FOLDER,
        ] {
            assert!(r.bottom() <= BOTTOM_Y, "{r:?} runs into the bottom bar");
        }
        for r in [news_card(2), SAVE_NAME, PLAY] {
            assert!(r.right() <= MAIN_W && r.x >= 0);
        }
    }

    #[test]
    fn right_to_left_order() {
        assert!(tab(Tab::Home).x > tab(Tab::Account).x);
        assert!(tab(Tab::Account).x > tab(Tab::Settings).x);
        assert!(news_card(0).x > news_card(1).x);
        let row = setting_row(0);
        assert!(segment(row, 0, 3).x > segment(row, 1, 3).x);
    }

    #[test]
    fn hit_testing() {
        let c = profile_row(2);
        assert_eq!(
            hit_test(c.x + 5, c.y + 5, Tab::Home, 4, true),
            Some(Hit::Profile(2))
        );
        assert_eq!(hit_test(c.x + 5, c.y + 5, Tab::Home, 2, true), None);
        assert_eq!(
            hit_test(PLAY.x + 1, PLAY.y + 1, Tab::Settings, 1, true),
            Some(Hit::Play)
        );
        let s = segment(setting_row(0), 2, 3);
        assert_eq!(
            hit_test(s.x + 3, s.y + 3, Tab::Settings, 1, true),
            Some(Hit::Server(ServerChoice::Global))
        );
        assert_eq!(hit_test(s.x + 3, s.y + 3, Tab::Home, 1, true), None);
        assert_eq!(
            hit_test(NEW_PROFILE.x + 2, NEW_PROFILE.y + 2, Tab::Home, 1, false),
            None
        );
        assert!(is_caption(400, 10));
        assert_eq!(Tab::Settings.next(), Tab::Home);
    }
}
