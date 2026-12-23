//! Geometry of the picker window (client pixels) and hit testing.
//! Everything is laid out right-to-left: profile 1 is the right-most card,
//! «شروع» the right-most button, labels sit to the right of their controls.
use crate::server::ServerChoice;
use crate::settings::PROFILE_COUNT;

pub const WIDTH: i32 = 720;
pub const HEIGHT: i32 = 492;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
}

/// Something clickable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// Profile card, 1-based.
    Card(usize),
    Start,
    Create,
    Quit,
    Server(ServerChoice),
    /// Graphics toggle: automatic / software OpenGL ("safe graphics").
    Graphics,
}

pub const LOGO: Rect = Rect::new(0, 10, WIDTH, 92);
pub const SUBTITLE: Rect = Rect::new(0, 104, WIDTH, 34);

const MARGIN: i32 = 36;
const CARD_W: i32 = 150;
const CARD_H: i32 = 142;
const CARD_GAP: i32 = (WIDTH - 2 * MARGIN - 4 * CARD_W) / 3;
const CARD_Y: i32 = 146;

pub fn card(n: usize) -> Rect {
    debug_assert!((1..=PROFILE_COUNT).contains(&n));
    let from_right = n as i32 - 1;
    let x = WIDTH - MARGIN - CARD_W - from_right * (CARD_W + CARD_GAP);
    Rect::new(x, CARD_Y, CARD_W, CARD_H)
}

const BTN_W: i32 = 200;
const BTN_H: i32 = 54;
const BTN_Y: i32 = 304;
const BTN_GAP: i32 = (WIDTH - 2 * MARGIN - 3 * BTN_W) / 2;

pub fn button(hit: Hit) -> Rect {
    let slot = match hit {
        Hit::Start => 0,
        Hit::Create => 1,
        _ => 2,
    };
    Rect::new(
        WIDTH - MARGIN - BTN_W - slot * (BTN_W + BTN_GAP),
        BTN_Y,
        BTN_W,
        BTN_H,
    )
}

/// Row of label + control, centred, label on the right.
const ROW_LABEL_W: i32 = 64;
const ROW_GAP: i32 = 12;
const ROW_CONTROL_W: i32 = 330;
const ROW_X: i32 = (WIDTH - ROW_LABEL_W - ROW_GAP - ROW_CONTROL_W) / 2;

pub const NAME_Y: i32 = 376;
pub const NAME_H: i32 = 30;
pub const NAME_LABEL: Rect =
    Rect::new(ROW_X + ROW_CONTROL_W + ROW_GAP, NAME_Y, ROW_LABEL_W, NAME_H);
/// The native EDIT control.
pub const NAME_EDIT: Rect = Rect::new(ROW_X, NAME_Y, ROW_CONTROL_W, NAME_H);

pub const SERVER_Y: i32 = 418;
pub const SERVER_H: i32 = 32;
pub const SERVER_LABEL: Rect = Rect::new(
    ROW_X + ROW_CONTROL_W + ROW_GAP,
    SERVER_Y,
    ROW_LABEL_W,
    SERVER_H,
);
const PILL_GAP: i32 = 12;
const PILL_W: i32 = (ROW_CONTROL_W - 2 * PILL_GAP) / 3;

/// Server pills, right to left: Iran, Auto, Global.
pub fn server_pill(choice: ServerChoice) -> Rect {
    let slot = match choice {
        ServerChoice::Iran => 0,
        ServerChoice::Auto => 1,
        ServerChoice::Global => 2,
    };
    Rect::new(
        ROW_X + ROW_CONTROL_W - PILL_W - slot * (PILL_W + PILL_GAP),
        SERVER_Y,
        PILL_W,
        SERVER_H,
    )
}

/// Graphics toggle, bottom-left corner of the server row.
pub const GRAPHICS: Rect = Rect::new(14, SERVER_Y, ROW_X - 28, SERVER_H);

pub const STATUS: Rect = Rect::new(0, 458, WIDTH, 28);

pub fn hit_test(x: i32, y: i32) -> Option<Hit> {
    for n in 1..=PROFILE_COUNT {
        if card(n).contains(x, y) {
            return Some(Hit::Card(n));
        }
    }
    for b in [Hit::Start, Hit::Create, Hit::Quit] {
        if button(b).contains(x, y) {
            return Some(b);
        }
    }
    if GRAPHICS.contains(x, y) {
        return Some(Hit::Graphics);
    }
    ServerChoice::ALL
        .into_iter()
        .find(|c| server_pill(*c).contains(x, y))
        .map(Hit::Server)
}

/// Keyboard navigation in an RTL row: Left moves to the next profile
/// (further left on screen), Right to the previous one. Wraps around.
pub fn next_profile(current: usize, left_arrow: bool) -> usize {
    let n = PROFILE_COUNT;
    if left_arrow {
        current % n + 1
    } else {
        (current + n - 2) % n + 1
    }
}

// RTL: labels sit to the right of their controls.
const _: () = assert!(NAME_LABEL.x > NAME_EDIT.x && SERVER_LABEL.x > NAME_EDIT.x);

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(r: Rect) -> bool {
        r.x >= 0 && r.y >= 0 && r.right() <= WIDTH && r.bottom() <= HEIGHT
    }

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        let mut rects: Vec<Rect> = (1..=4).map(card).collect();
        rects.extend([Hit::Start, Hit::Create, Hit::Quit].map(button));
        rects.extend(ServerChoice::ALL.map(server_pill));
        rects.extend([NAME_LABEL, NAME_EDIT, SERVER_LABEL, GRAPHICS, STATUS]);
        for (i, a) in rects.iter().enumerate() {
            assert!(inside(*a), "{a:?} outside the window");
            for b in rects.iter().skip(i + 1) {
                let overlap =
                    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
                assert!(!overlap, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn right_to_left_order() {
        assert!(card(1).x > card(2).x && card(2).x > card(3).x && card(3).x > card(4).x);
        assert!(button(Hit::Start).x > button(Hit::Create).x);
        assert!(button(Hit::Create).x > button(Hit::Quit).x);
        assert!(server_pill(ServerChoice::Iran).x > server_pill(ServerChoice::Global).x);
    }

    #[test]
    fn hits() {
        let c = card(3);
        assert_eq!(hit_test(c.x + 5, c.y + 5), Some(Hit::Card(3)));
        let s = button(Hit::Start);
        assert_eq!(hit_test(s.x + s.w / 2, s.y + s.h / 2), Some(Hit::Start));
        let p = server_pill(ServerChoice::Auto);
        assert_eq!(
            hit_test(p.x + 1, p.y + 1),
            Some(Hit::Server(ServerChoice::Auto))
        );
        assert_eq!(
            hit_test(GRAPHICS.x + 2, GRAPHICS.y + 2),
            Some(Hit::Graphics)
        );
        assert_eq!(hit_test(1, 1), None);
    }

    #[test]
    fn arrows_follow_the_screen() {
        assert_eq!(next_profile(1, true), 2);
        assert_eq!(next_profile(4, true), 1);
        assert_eq!(next_profile(1, false), 4);
        assert_eq!(next_profile(3, false), 2);
    }
}
