//! Where the game window goes.
use crate::geom::Rect;
use crate::settings::{SavedRect, WindowMode, RESOLUTIONS};

/// Space a window frame adds around the client area (left, top, right, bottom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Frame {
    fn w(&self) -> i32 {
        self.l + self.r
    }
    fn h(&self) -> i32 {
        self.t + self.b
    }
}

/// Client size actually used for `size` in a work area: a preset that does
/// not fit becomes the largest preset that does; a custom size is clamped to
/// the work area (the game letterboxes its 16:9 picture inside any size).
pub fn fit_size(size: (u32, u32), frame: Frame, work: Rect) -> (i32, i32) {
    let max_w = (work.w - frame.w()).max(320);
    let max_h = (work.h - frame.h()).max(180);
    let fits = |(w, h): (u32, u32)| w as i32 <= max_w && h as i32 <= max_h;
    if fits(size) {
        return (size.0 as i32, size.1 as i32);
    }
    if RESOLUTIONS.contains(&size) {
        if let Some(p) = RESOLUTIONS.iter().rev().find(|p| fits(**p)) {
            return (p.0 as i32, p.1 as i32);
        }
    }
    ((size.0 as i32).min(max_w), (size.1 as i32).min(max_h))
}

/// The game window's outer rectangle: the whole monitor for full screen,
/// else the remembered client rectangle plus `frame` (kept inside the work
/// area) or the chosen client size plus `frame`, centred in the work area.
pub fn game_rect(
    mode: WindowMode,
    size: (u32, u32),
    saved: Option<SavedRect>,
    frame: Frame,
    monitor: Rect,
    work: Rect,
) -> Rect {
    if mode == WindowMode::Fullscreen {
        return monitor;
    }
    if let Some(s) = saved {
        let w = (s.w + frame.w()).min(work.w).max(320);
        let h = (s.h + frame.h()).min(work.h).max(180);
        let x = (s.x - frame.l).clamp(work.x, (work.right() - w).max(work.x));
        let y = (s.y - frame.t).clamp(work.y, (work.bottom() - h).max(work.y));
        return Rect::new(x, y, w, h);
    }
    let (cw, ch) = fit_size(size, frame, work);
    let (w, h) = (cw + frame.w(), ch + frame.h());
    Rect::new(work.x + (work.w - w) / 2, work.y + (work.h - h) / 2, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Rect = Rect::new(0, 0, 1920, 1080);
    const WORK: Rect = Rect::new(0, 0, 1920, 1040);
    const FRAME: Frame = Frame {
        l: 8,
        t: 31,
        r: 8,
        b: 8,
    };

    #[test]
    fn modes() {
        let none = Frame::default();
        assert_eq!(
            game_rect(WindowMode::Fullscreen, (1280, 720), None, none, MON, WORK),
            MON
        );
        let r = game_rect(WindowMode::Borderless, (1280, 720), None, none, MON, WORK);
        assert_eq!(r, Rect::new(320, 160, 1280, 720));
        let r = game_rect(WindowMode::Windowed, (1280, 720), None, FRAME, MON, WORK);
        assert_eq!((r.w, r.h), (1296, 759), "client 1280 x 720 + frame");
    }

    #[test]
    fn presets_and_custom_sizes_fit() {
        // 1920 x 1080 does not fit a 1040 px tall work area with a frame:
        // the largest preset that does
        assert_eq!(fit_size((1920, 1080), FRAME, WORK), (1600, 900));
        // a 1024 x 768 screen: 960 x 540
        let small = Rect::new(0, 0, 1024, 728);
        assert_eq!(fit_size((1280, 720), FRAME, small), (960, 540));
        // custom: clamped
        assert_eq!(fit_size((3000, 700), FRAME, WORK), (1904, 700));
        assert_eq!(fit_size((1440, 810), FRAME, WORK), (1440, 810));
    }

    #[test]
    fn remembered_rect_stays_on_screen() {
        // saved = client rectangle; the frame goes around it
        let s = SavedRect {
            x: 1800,
            y: -50,
            w: 900,
            h: 500,
        };
        let r = game_rect(WindowMode::Windowed, (1280, 720), Some(s), FRAME, MON, WORK);
        assert_eq!(r, Rect::new(1920 - 916, 0, 916, 539));
        let s = SavedRect {
            x: 200,
            y: 131,
            w: 1280,
            h: 720,
        };
        let r = game_rect(WindowMode::Windowed, (1280, 720), Some(s), FRAME, MON, WORK);
        assert_eq!(r, Rect::new(192, 100, 1296, 759), "same client place");
        let r = game_rect(
            WindowMode::Borderless,
            (1280, 720),
            Some(s),
            Frame::default(),
            MON,
            WORK,
        );
        assert_eq!(r, Rect::new(200, 131, 1280, 720));
        let r = game_rect(
            WindowMode::Fullscreen,
            (1280, 720),
            Some(s),
            FRAME,
            MON,
            WORK,
        );
        assert_eq!(r, MON);
    }
}
