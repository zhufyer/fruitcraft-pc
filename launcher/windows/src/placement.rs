//! Where the borderless game window goes.
use crate::geom::Rect;
use crate::settings::WindowMode;

/// The game's window rectangle for `mode`: the whole monitor for full screen,
/// otherwise the largest 16:9 rectangle that fits `scale` percent of the work
/// area, centred in it.
pub fn game_rect(mode: WindowMode, scale: u32, monitor: Rect, work: Rect) -> Rect {
    match mode {
        WindowMode::Fullscreen => monitor,
        WindowMode::Windowed => {
            let scale = scale.clamp(30, 100) as i64;
            let max_w = (work.w as i64 * scale / 100).max(320);
            let max_h = (work.h as i64 * scale / 100).max(180);
            let (w, h) = if max_w * 9 <= max_h * 16 {
                (max_w, max_w * 9 / 16)
            } else {
                (max_h * 16 / 9, max_h)
            };
            let (w, h) = (w as i32, h as i32);
            Rect::new(work.x + (work.w - w) / 2, work.y + (work.h - h) / 2, w, h)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rects() {
        let mon = Rect::new(0, 0, 1920, 1080);
        let work = Rect::new(0, 0, 1920, 1040);
        assert_eq!(game_rect(WindowMode::Fullscreen, 85, mon, work), mon);
        let r = game_rect(WindowMode::Windowed, 100, mon, work);
        assert_eq!((r.w, r.h), (1848, 1040));
        assert_eq!(r.x, 36);
        let r = game_rect(WindowMode::Windowed, 70, mon, work);
        assert!(r.w * 9 == r.h * 16 || (r.w * 9 - r.h * 16).abs() < 16);
        assert!(r.h <= 1040 * 70 / 100 && r.w <= 1920 * 70 / 100);
        // portrait-ish work area: width limits
        let r = game_rect(
            WindowMode::Windowed,
            100,
            mon,
            Rect::new(100, 0, 1000, 1000),
        );
        assert_eq!((r.x, r.w, r.h), (100, 1000, 562));
    }
}
