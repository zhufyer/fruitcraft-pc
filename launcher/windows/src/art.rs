//! Software drawing into a 32-bit `0xAARRGGBB` pixel buffer: the game's
//! splash art as the background, plus anti-aliased rounded shapes with real
//! alpha (GDI itself has neither).
use crate::geom::Rect;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Image {
    pub w: i32,
    pub h: i32,
    /// Row-major, `0xAARRGGBB`, straight (not premultiplied) alpha.
    pub px: Vec<u32>,
}

impl Image {
    pub fn new(w: i32, h: i32, fill: u32) -> Image {
        Image {
            w,
            h,
            px: vec![fill; (w.max(0) * h.max(0)) as usize],
        }
    }

    fn at(&self, x: i32, y: i32) -> u32 {
        self.px[(y * self.w + x) as usize]
    }
}

/// Decodes a PNG (any bit depth / colour type) to RGBA.
#[allow(dead_code)] // the installer only decodes embedded bytes
pub fn load_png(path: &Path) -> Result<Image, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_png(BufReader::new(file)).map_err(|e| format!("{}: {e}", path.display()))
}

/// Decodes PNG bytes (art embedded in the program).
#[allow(dead_code)] // the launcher reads its art from the game folder
pub fn load_png_bytes(bytes: &[u8]) -> Result<Image, String> {
    decode_png(std::io::Cursor::new(bytes))
}

fn decode_png<R: std::io::Read>(input: R) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(input);
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let channels = info.color_type.samples();
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &buf[y * info.line_size..][..w * channels];
        for p in row.chunks_exact(channels) {
            let (r, g, b, a) = match channels {
                4 => (p[0], p[1], p[2], p[3]),
                2 => (p[0], p[0], p[0], p[1]),
                3 => (p[0], p[1], p[2], 255),
                _ => (p[0], p[0], p[0], 255),
            };
            px.push(u32::from_be_bytes([a, r, g, b]));
        }
    }
    Ok(Image {
        w: w as i32,
        h: h as i32,
        px,
    })
}

/// Area-averaging resample of `src`'s sub-rectangle to `dw` x `dh`.
fn resample(src: &Image, sx: f32, sy: f32, sw: f32, sh: f32, dw: i32, dh: i32) -> Image {
    let mut out = Image::new(dw, dh, 0);
    let fx = sw / dw as f32;
    let fy = sh / dh as f32;
    for y in 0..dh {
        let y0 = (sy + y as f32 * fy) as i32;
        let y1 = ((sy + (y + 1) as f32 * fy) as i32).max(y0 + 1).min(src.h);
        for x in 0..dw {
            let x0 = (sx + x as f32 * fx) as i32;
            let x1 = ((sx + (x + 1) as f32 * fx) as i32).max(x0 + 1).min(src.w);
            let (mut a, mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for yy in y0.clamp(0, src.h - 1)..y1.max(1) {
                for xx in x0.clamp(0, src.w - 1)..x1.max(1) {
                    let p = src.at(xx, yy);
                    let pa = p >> 24;
                    a += pa;
                    // weight colour by alpha so transparent pixels do not darken edges
                    r += ((p >> 16) & 0xFF) * pa;
                    g += ((p >> 8) & 0xFF) * pa;
                    b += (p & 0xFF) * pa;
                    n += 1;
                }
            }
            let px = if a == 0 {
                0
            } else {
                ((a / n) << 24) | ((r / a) << 16) | ((g / a) << 8) | (b / a)
            };
            out.px[(y * dw + x) as usize] = px;
        }
    }
    out
}

/// Scales to cover `w` x `h` completely (centre crop, no distortion).
pub fn cover(src: &Image, w: i32, h: i32) -> Image {
    let want = w as f32 / h as f32;
    let have = src.w as f32 / src.h as f32;
    let (sw, sh) = if have > want {
        (src.h as f32 * want, src.h as f32)
    } else {
        (src.w as f32, src.w as f32 / want)
    };
    resample(
        src,
        (src.w as f32 - sw) / 2.0,
        (src.h as f32 - sh) / 2.0,
        sw,
        sh,
        w,
        h,
    )
}

/// Scales to height `h`, keeping the aspect ratio.
#[allow(dead_code)]
pub fn fit_height(src: &Image, h: i32) -> Image {
    let w = ((src.w as f32) * h as f32 / src.h as f32).round().max(1.0) as i32;
    resample(src, 0.0, 0.0, src.w as f32, src.h as f32, w, h)
}

/// Darkens every pixel by `pct` percent (keeps alpha).
pub fn darken(img: &mut Image, pct: u32) {
    let keep = 100 - pct.min(100);
    for p in img.px.iter_mut() {
        let a = *p & 0xFF00_0000;
        let r = ((*p >> 16) & 0xFF) * keep / 100;
        let g = ((*p >> 8) & 0xFF) * keep / 100;
        let b = (*p & 0xFF) * keep / 100;
        *p = a | (r << 16) | (g << 8) | b;
    }
}

#[inline]
fn blend(dst: u32, rgb: u32, alpha: u32) -> u32 {
    if alpha == 0 {
        return dst;
    }
    let inv = 255 - alpha;
    let mix = |s: u32, d: u32| (s * alpha + d * inv + 127) / 255;
    let r = mix((rgb >> 16) & 0xFF, (dst >> 16) & 0xFF);
    let g = mix((rgb >> 8) & 0xFF, (dst >> 8) & 0xFF);
    let b = mix(rgb & 0xFF, dst & 0xFF);
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// Draws `src` over `dst` with its alpha at (`x`, `y`), clipped.
pub fn draw_over(dst: &mut Image, src: &Image, x: i32, y: i32) {
    for sy in 0..src.h {
        let ty = y + sy;
        if ty < 0 || ty >= dst.h {
            continue;
        }
        for sx in 0..src.w {
            let tx = x + sx;
            if tx < 0 || tx >= dst.w {
                continue;
            }
            let s = src.at(sx, sy);
            let i = (ty * dst.w + tx) as usize;
            dst.px[i] = blend(dst.px[i], s & 0xFF_FFFF, s >> 24);
        }
    }
}

/// Coverage (0..=1) of pixel (px, py) by a rounded rectangle, 4x4 supersampled
/// only near the corners.
fn rr_coverage(px: i32, py: i32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let inside = |fx: f32, fy: f32| -> bool {
        if fx < x || fy < y || fx >= x + w || fy >= y + h {
            return false;
        }
        let cx = if fx < x + r {
            x + r
        } else if fx > x + w - r {
            x + w - r
        } else {
            fx
        };
        let cy = if fy < y + r {
            y + r
        } else if fy > y + h - r {
            y + h - r
        } else {
            fy
        };
        let (dx, dy) = (fx - cx, fy - cy);
        dx * dx + dy * dy <= r * r
    };
    let near_corner = {
        let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
        (fx < x + r + 1.0 || fx > x + w - r - 1.0) && (fy < y + r + 1.0 || fy > y + h - r - 1.0)
    };
    if !near_corner {
        return if inside(px as f32 + 0.5, py as f32 + 0.5) {
            1.0
        } else {
            0.0
        };
    }
    let mut hits = 0;
    for sy in 0..4 {
        for sx in 0..4 {
            if inside(
                px as f32 + (sx as f32 + 0.5) / 4.0,
                py as f32 + (sy as f32 + 0.5) / 4.0,
            ) {
                hits += 1;
            }
        }
    }
    hits as f32 / 16.0
}

/// Fills an anti-aliased rounded rectangle with `rgb` at `alpha` (0..=255).
pub fn fill_round_rect(img: &mut Image, rect: Rect, radius: i32, rgb: u32, alpha: u32) {
    let Rect { x, y, w, h } = rect;
    let r = radius.min(w / 2).min(h / 2) as f32;
    for py in y.max(0)..(y + h).min(img.h) {
        for px in x.max(0)..(x + w).min(img.w) {
            let cov = rr_coverage(px, py, x as f32, y as f32, w as f32, h as f32, r);
            if cov > 0.0 {
                let i = (py * img.w + px) as usize;
                img.px[i] = blend(img.px[i], rgb, (alpha as f32 * cov) as u32);
            }
        }
    }
}

/// Strokes the outline of a rounded rectangle, `width` pixels thick (inside).
pub fn stroke_round_rect(
    img: &mut Image,
    rect: Rect,
    radius: i32,
    width: i32,
    rgb: u32,
    alpha: u32,
) {
    let Rect { x, y, w, h } = rect;
    let r = radius.min(w / 2).min(h / 2) as f32;
    let t = width as f32;
    for py in y.max(0)..(y + h).min(img.h) {
        for px in x.max(0)..(x + w).min(img.w) {
            let outer = rr_coverage(px, py, x as f32, y as f32, w as f32, h as f32, r);
            if outer <= 0.0 {
                continue;
            }
            let inner = rr_coverage(
                px,
                py,
                x as f32 + t,
                y as f32 + t,
                w as f32 - 2.0 * t,
                h as f32 - 2.0 * t,
                (r - t).max(0.0),
            );
            let cov = (outer - inner).max(0.0);
            if cov > 0.0 {
                let i = (py * img.w + px) as usize;
                img.px[i] = blend(img.px[i], rgb, (alpha as f32 * cov) as u32);
            }
        }
    }
}

/// Fills a plain rectangle with `rgb` at `alpha`.
pub fn fill_rect(img: &mut Image, rect: Rect, rgb: u32, alpha: u32) {
    for py in rect.y.max(0)..rect.bottom().min(img.h) {
        for px in rect.x.max(0)..rect.right().min(img.w) {
            let i = (py * img.w + px) as usize;
            img.px[i] = blend(img.px[i], rgb, alpha);
        }
    }
}

fn lerp(a: u32, b: u32, t: f32) -> u32 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u32
}

fn lerp_rgb(a: u32, b: u32, t: f32) -> u32 {
    (lerp((a >> 16) & 0xFF, (b >> 16) & 0xFF, t) << 16)
        | (lerp((a >> 8) & 0xFF, (b >> 8) & 0xFF, t) << 8)
        | lerp(a & 0xFF, b & 0xFF, t)
}

/// Vertical gradient from (`top`, `top_alpha`) to (`bottom`, `bottom_alpha`).
pub fn gradient_v(img: &mut Image, rect: Rect, top: (u32, u32), bottom: (u32, u32)) {
    let span = (rect.h - 1).max(1) as f32;
    for py in rect.y.max(0)..rect.bottom().min(img.h) {
        let t = (py - rect.y) as f32 / span;
        let rgb = lerp_rgb(top.0, bottom.0, t);
        let a = lerp(top.1, bottom.1, t);
        for px in rect.x.max(0)..rect.right().min(img.w) {
            let i = (py * img.w + px) as usize;
            img.px[i] = blend(img.px[i], rgb, a);
        }
    }
}

/// Horizontal gradient from (`left`, `left_alpha`) to (`right`, `right_alpha`).
pub fn gradient_h(img: &mut Image, rect: Rect, left: (u32, u32), right: (u32, u32)) {
    let span = (rect.w - 1).max(1) as f32;
    for px in rect.x.max(0)..rect.right().min(img.w) {
        let t = (px - rect.x) as f32 / span;
        let rgb = lerp_rgb(left.0, right.0, t);
        let a = lerp(left.1, right.1, t);
        for py in rect.y.max(0)..rect.bottom().min(img.h) {
            let i = (py * img.w + px) as usize;
            img.px[i] = blend(img.px[i], rgb, a);
        }
    }
}

/// Rounded rectangle filled with a vertical gradient (buttons).
pub fn fill_round_rect_v(
    img: &mut Image,
    rect: Rect,
    radius: i32,
    top: u32,
    bottom: u32,
    alpha: u32,
) {
    let Rect { x, y, w, h } = rect;
    let r = radius.min(w / 2).min(h / 2) as f32;
    let span = (h - 1).max(1) as f32;
    for py in y.max(0)..(y + h).min(img.h) {
        let rgb = lerp_rgb(top, bottom, (py - y) as f32 / span);
        for px in x.max(0)..(x + w).min(img.w) {
            let cov = rr_coverage(px, py, x as f32, y as f32, w as f32, h as f32, r);
            if cov > 0.0 {
                let i = (py * img.w + px) as usize;
                img.px[i] = blend(img.px[i], rgb, (alpha as f32 * cov) as u32);
            }
        }
    }
}

/// Soft shadow: a few widening translucent rounded rectangles.
#[allow(dead_code)] // the installer
pub fn shadow(img: &mut Image, rect: Rect, radius: i32, strength: u32) {
    for i in (1..=6).rev() {
        let r = Rect::new(rect.x - i, rect.y - i + 3, rect.w + 2 * i, rect.h + 2 * i);
        fill_round_rect(img, r, radius + i, 0x000000, strength / (i as u32 + 1));
    }
}

/// Copies `src` (opaque) into `dst` at (`x`, `y`), clipped.
pub fn blit(dst: &mut Image, src: &Image, x: i32, y: i32) {
    for sy in 0..src.h {
        let ty = y + sy;
        if ty < 0 || ty >= dst.h {
            continue;
        }
        for sx in 0..src.w {
            let tx = x + sx;
            if tx < 0 || tx >= dst.w {
                continue;
            }
            dst.px[(ty * dst.w + tx) as usize] = src.at(sx, sy) | 0xFF00_0000;
        }
    }
}

/// Draws `src` scaled to fit inside a `w` x `h` box (centred), keeping its aspect.
pub fn fit_into(src: &Image, w: i32, h: i32) -> Image {
    let s = (w as f32 / src.w as f32).min(h as f32 / src.h as f32);
    let dw = ((src.w as f32 * s).round() as i32).max(1);
    let dh = ((src.h as f32 * s).round() as i32).max(1);
    resample(src, 0.0, 0.0, src.w as f32, src.h as f32, dw, dh)
}

// ------------------------------------------------------------------ brand shapes (0.2.2)

/// Coverage of pixel (px, py) by a parallelogram whose top edge is shifted
/// `skew` pixels to the right of its bottom edge (the angled "PLAY" / "DEV"
/// tags of the brand), 4x4 supersampled on the slanted sides.
fn para_coverage(px: i32, py: i32, r: Rect, skew: f32) -> f32 {
    let h = r.h.max(1) as f32;
    let inside = |fx: f32, fy: f32| -> bool {
        if fy < r.y as f32 || fy >= (r.y + r.h) as f32 {
            return false;
        }
        // at the bottom the shape spans [x, x + w - skew], at the top [x + skew, x + w]
        let t = 1.0 - (fy - r.y as f32) / h;
        let left = r.x as f32 + skew.max(0.0) * t + (-skew).max(0.0) * (1.0 - t);
        let right = left + r.w as f32 - skew.abs();
        fx >= left && fx < right
    };
    let mut hits = 0;
    for sy in 0..4 {
        for sx in 0..4 {
            if inside(
                px as f32 + (sx as f32 + 0.5) / 4.0,
                py as f32 + (sy as f32 + 0.5) / 4.0,
            ) {
                hits += 1;
            }
        }
    }
    hits as f32 / 16.0
}

/// Fills an anti-aliased parallelogram ("angled tag") inside `rect`; `skew`
/// is how far the top edge leans right (negative: left).
pub fn fill_parallelogram(img: &mut Image, rect: Rect, skew: i32, rgb: u32, alpha: u32) {
    for py in rect.y.max(0)..rect.bottom().min(img.h) {
        for px in rect.x.max(0)..rect.right().min(img.w) {
            let cov = para_coverage(px, py, rect, skew as f32);
            if cov > 0.0 {
                let i = (py * img.w + px) as usize;
                img.px[i] = blend(img.px[i], rgb, (alpha as f32 * cov) as u32);
            }
        }
    }
}

/// A parallelogram with a vertical colour gradient.
#[allow(dead_code)]
pub fn fill_parallelogram_v(
    img: &mut Image,
    rect: Rect,
    skew: i32,
    top: u32,
    bottom: u32,
    alpha: u32,
) {
    let span = (rect.h - 1).max(1) as f32;
    for py in rect.y.max(0)..rect.bottom().min(img.h) {
        let rgb = lerp_rgb(top, bottom, (py - rect.y) as f32 / span);
        for px in rect.x.max(0)..rect.right().min(img.w) {
            let cov = para_coverage(px, py, rect, skew as f32);
            if cov > 0.0 {
                let i = (py * img.w + px) as usize;
                img.px[i] = blend(img.px[i], rgb, (alpha as f32 * cov) as u32);
            }
        }
    }
}

/// Draws `src` over `dst` with its alpha multiplied by `alpha` (0..=255).
#[allow(dead_code)]
pub fn draw_over_alpha(dst: &mut Image, src: &Image, x: i32, y: i32, alpha: u32) {
    if alpha >= 255 {
        return draw_over(dst, src, x, y);
    }
    for sy in 0..src.h {
        let ty = y + sy;
        if ty < 0 || ty >= dst.h {
            continue;
        }
        for sx in 0..src.w {
            let tx = x + sx;
            if tx < 0 || tx >= dst.w {
                continue;
            }
            let s = src.at(sx, sy);
            let i = (ty * dst.w + tx) as usize;
            dst.px[i] = blend(dst.px[i], s & 0xFF_FFFF, (s >> 24) * alpha / 255);
        }
    }
}

/// `src` scaled to exactly `w` x `h` (area average; for animation frames).
#[allow(dead_code)]
pub fn scaled(src: &Image, w: i32, h: i32) -> Image {
    resample(
        src,
        0.0,
        0.0,
        src.w as f32,
        src.h as f32,
        w.max(1),
        h.max(1),
    )
}

/// "Over" compositing into a buffer that has its own (straight) alpha: the
/// result stays translucent where both are (the intro overlay).
#[allow(dead_code)]
pub fn composite_rgba(dst: &mut Image, src: &Image, x: i32, y: i32, alpha: u32) {
    for sy in 0..src.h {
        let ty = y + sy;
        if ty < 0 || ty >= dst.h {
            continue;
        }
        for sx in 0..src.w {
            let tx = x + sx;
            if tx < 0 || tx >= dst.w {
                continue;
            }
            let s = src.at(sx, sy);
            let sa = (s >> 24) * alpha / 255;
            if sa == 0 {
                continue;
            }
            let i = (ty * dst.w + tx) as usize;
            let d = dst.px[i];
            let da = d >> 24;
            let oa = sa + da * (255 - sa) / 255;
            if oa == 0 {
                continue;
            }
            let ch = |shift: u32| {
                let sc = (s >> shift) & 0xFF;
                let dc = (d >> shift) & 0xFF;
                ((sc * sa + dc * da * (255 - sa) / 255) / oa).min(255)
            };
            dst.px[i] = (oa << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0);
        }
    }
}

/// `src` cropped to a centred square, scaled to `d` x `d` and cut to an
/// anti-aliased circle (profile pictures).
#[allow(dead_code)] // launcher only
pub fn circle(src: &Image, d: i32) -> Image {
    let mut out = cover(src, d, d);
    let r = d as f32 / 2.0;
    for y in 0..d {
        for x in 0..d {
            let cov = rr_coverage(x, y, 0.0, 0.0, d as f32, d as f32, r);
            let i = (y * d + x) as usize;
            let a = ((out.px[i] >> 24) as f32 * cov) as u32;
            out.px[i] = (a << 24) | (out.px[i] & 0xFF_FFFF);
        }
    }
    out
}

/// Straight -> premultiplied alpha (what GDI's AlphaBlend expects).
#[allow(dead_code)]
pub fn premultiplied(img: &Image) -> Image {
    let mut out = img.clone();
    for p in out.px.iter_mut() {
        let a = *p >> 24;
        let m = |c: u32| c * a / 255;
        *p = (a << 24) | (m((*p >> 16) & 0xFF) << 16) | (m((*p >> 8) & 0xFF) << 8) | m(*p & 0xFF);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_cut() {
        let c = circle(&Image::new(40, 20, 0xFF16_C45F), 10);
        assert_eq!((c.w, c.h), (10, 10));
        assert_eq!(c.px[0] >> 24, 0, "corner transparent");
        assert_eq!(c.px[5 * 10 + 5], 0xFF16_C45F, "centre opaque");
    }

    #[test]
    fn parallelogram_leans_right() {
        let mut img = Image::new(40, 10, 0xFF00_0000);
        fill_parallelogram(&mut img, Rect::new(0, 0, 40, 10), 10, 0x16C45F, 255);
        // top row starts at x=10, bottom row ends at x=30
        assert_eq!(img.px[5] & 0xFF_FFFF, 0);
        assert_eq!(img.px[15] & 0xFF_FFFF, 0x16C45F);
        assert_eq!(img.px[9 * 40 + 2] & 0xFF_FFFF, 0x16C45F);
        assert_eq!(img.px[9 * 40 + 35] & 0xFF_FFFF, 0);
        let mut o = Image::new(4, 1, 0x8000_0000);
        composite_rgba(&mut o, &Image::new(1, 1, 0xFFFF_FFFF), 1, 0, 255);
        assert_eq!(o.px[1], 0xFFFF_FFFF);
        assert_eq!(
            premultiplied(&Image::new(1, 1, 0x80FF_0000)).px[0],
            0x8080_0000
        );
    }

    #[test]
    fn cover_keeps_aspect() {
        let mut src = Image::new(200, 100, 0xFF00_0000);
        // left half red, right half blue
        for y in 0..100 {
            for x in 100..200 {
                src.px[(y * 200 + x) as usize] = 0xFF00_00FF;
            }
            for x in 0..100 {
                src.px[(y * 200 + x) as usize] = 0xFFFF_0000;
            }
        }
        let c = cover(&src, 50, 50); // square crop of the centre
        assert_eq!((c.w, c.h), (50, 50));
        assert_eq!(c.at(0, 25), 0xFFFF_0000);
        assert_eq!(c.at(49, 25), 0xFF00_00FF);
        let f = fit_height(&src, 10);
        assert_eq!((f.w, f.h), (20, 10));
    }

    #[test]
    fn shapes_and_blending() {
        let mut img = Image::new(40, 40, 0xFF00_0000);
        fill_round_rect(&mut img, Rect::new(0, 0, 40, 40), 10, 0xFFFFFF, 255);
        assert_eq!(img.at(20, 20), 0xFFFF_FFFF); // centre filled
        assert_eq!(img.at(0, 0), 0xFF00_0000); // corner cut off
        let partial = img
            .px
            .iter()
            .filter(|p| {
                let v = **p & 0xFF;
                v > 0 && v < 255
            })
            .count();
        assert!(
            partial >= 8,
            "corners must be anti-aliased ({partial} partial pixels)"
        );

        let mut ring = Image::new(40, 40, 0xFF00_0000);
        stroke_round_rect(&mut ring, Rect::new(0, 0, 40, 40), 10, 2, 0xFFFFFF, 255);
        assert_eq!(ring.at(20, 0), 0xFFFF_FFFF);
        assert_eq!(ring.at(20, 20), 0xFF00_0000); // hollow

        let mut half = Image::new(1, 1, 0xFF00_0000);
        fill_round_rect(&mut half, Rect::new(0, 0, 1, 1), 0, 0xFFFFFF, 128);
        assert_eq!(half.at(0, 0) & 0xFF, 128);

        let mut d = Image::new(2, 1, 0xFFFF_FFFF);
        darken(&mut d, 50);
        assert_eq!(d.at(0, 0), 0xFF7F_7F7F);
    }

    #[test]
    fn decodes_game_png_if_present() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../game/data/Assets-SD/Splash/Fruit-Craft-F@2x.png");
        if p.is_file() {
            let img = load_png(&p).unwrap();
            assert!(img.w > 100 && img.h > 50);
            assert!(
                img.px.iter().any(|p| p >> 24 == 0),
                "logo has transparent pixels"
            );
        }
    }
}
