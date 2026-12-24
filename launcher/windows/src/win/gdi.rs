//! GDI helpers shared by the launcher and the installer (the installer
//! includes this file with `#[path]`): an off-screen 32-bit canvas, the
//! embedded Vazirmatn fonts and right-to-left text drawing.
//!
//! Text is drawn by Windows (DrawTextW + DT_RTLREADING), which shapes and
//! orders Persian correctly; shapes and images are drawn in software
//! (`art.rs`) into the canvas first.
use crate::art::Image;
use crate::geom::Rect;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC,
    DeleteObject, DrawTextW, GdiAlphaBlend, GetDC, GetTextFaceW, ReleaseDC, SelectObject,
    SetBkMode, SetBrushOrgEx, SetGraphicsMode, SetStretchBltMode, SetTextColor, SetWorldTransform,
    StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_NOPREFIX,
    DT_PATH_ELLIPSIS, DT_RTLREADING, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FF_DONTCARE,
    GM_ADVANCED, HALFTONE, HBITMAP, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, SRCCOPY, TRANSPARENT,
    XFORM,
};

pub use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT};

pub const FONT_REGULAR: &[u8] = include_bytes!("../../res/fonts/Vazirmatn-FD-Regular.ttf");
pub const FONT_MEDIUM: &[u8] = include_bytes!("../../res/fonts/Vazirmatn-FD-Medium.ttf");
pub const FONT_BOLD: &[u8] = include_bytes!("../../res/fonts/Vazirmatn-FD-Bold.ttf");
pub const FONT_EXTRABOLD: &[u8] = include_bytes!("../../res/fonts/Vazirmatn-FD-ExtraBold.ttf");

/// GDI face names of the embedded fonts (name table id 1).
const FACE_REGULAR_BOLD: &str = "Vazirmatn FD"; // 400 and 700
const FACE_MEDIUM: &str = "Vazirmatn FD Medium"; // 500
const FACE_EXTRABOLD: &str = "Vazirmatn FD ExtraBold"; // 800

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Registers the embedded fonts for this process. Returns how many loaded.
pub fn load_embedded_fonts() -> usize {
    let mut n = 0;
    for data in [FONT_REGULAR, FONT_MEDIUM, FONT_BOLD, FONT_EXTRABOLD] {
        let count = 0u32;
        // SAFETY: data is a static byte slice; Windows copies it.
        let h = unsafe {
            AddFontMemResourceEx(
                data.as_ptr() as *const c_void,
                data.len() as u32,
                std::ptr::null(),
                &count,
            )
        };
        if !h.is_null() {
            n += 1;
        }
    }
    n
}

/// A font of the embedded family: weight 400, 500, 700 or 800 (falls back to
/// Tahoma when the fonts did not load).
pub fn font(px: i32, weight: i32, loaded: bool) -> HFONT {
    if !loaded {
        return make_font("Tahoma", px, if weight >= 600 { 700 } else { 400 });
    }
    let (face, w) = match weight {
        w if w >= 800 => (FACE_EXTRABOLD, 800),
        w if w >= 600 => (FACE_REGULAR_BOLD, 700),
        w if w >= 500 => (FACE_MEDIUM, 500),
        _ => (FACE_REGULAR_BOLD, 400),
    };
    make_font(face, px, w)
}

pub fn make_font(face: &str, px: i32, weight: i32) -> HFONT {
    let name = wide(face);
    // SAFETY: NUL-terminated face name.
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            FF_DONTCARE as u32,
            name.as_ptr(),
        )
    }
}

/// The face name GDI really picked for a font (it substitutes silently).
#[allow(dead_code)]
pub fn face_of(font: HFONT) -> String {
    // SAFETY: screen DC borrowed and released; buffer sized for the call.
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let old = SelectObject(dc, font as HGDIOBJ);
        let mut buf = [0u16; 64];
        let n = GetTextFaceW(dc, buf.len() as i32, buf.as_mut_ptr());
        SelectObject(dc, old);
        ReleaseDC(std::ptr::null_mut(), dc);
        String::from_utf16_lossy(&buf[..(n.max(1) - 1).max(0) as usize])
    }
}

/// Bold condensed Latin display face for the brand headings ("PLAY",
/// "PROFILES", ...): Bahnschrift's condensed cut (Windows 10+), else Impact,
/// else the embedded Vazirmatn ExtraBold.
#[allow(dead_code)]
pub fn condensed_font(px: i32, loaded: bool) -> HFONT {
    for (face, weight) in [
        ("Bahnschrift SemiBold Condensed", 600),
        ("Bahnschrift Condensed", 700),
        ("Bahnschrift", 700),
        ("Impact", 400),
    ] {
        let f = make_font(face, px, weight);
        if face_of(f).eq_ignore_ascii_case(face) {
            return f;
        }
        delete_font(f);
    }
    font(px, 800, loaded)
}

pub fn delete_font(f: HFONT) {
    if !f.is_null() {
        // SAFETY: a font we created and no longer select anywhere.
        unsafe { DeleteObject(f as HGDIOBJ) };
    }
}

/// COLORREF is 0x00BBGGRR.
pub fn colorref(rgb: u32) -> u32 {
    ((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF)
}

/// Off-screen 32-bit DIB the frame is composed in.
pub struct Canvas {
    pub dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
}

impl Canvas {
    pub fn new(reference: HDC, w: i32, h: i32) -> Option<Canvas> {
        // SAFETY: zeroed POD, then filled in.
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        // SAFETY: standard memory-DC + DIB section setup, every result checked.
        unsafe {
            let dc = CreateCompatibleDC(reference);
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                reference,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap as HGDIOBJ);
            Some(Canvas {
                dc,
                bitmap,
                old,
                bits: bits as *mut u32,
                w,
                h,
            })
        }
    }

    pub fn put(&mut self, img: &Image) {
        assert_eq!(img.px.len(), (self.w * self.h) as usize);
        // SAFETY: the DIB holds exactly w*h 32-bit pixels.
        unsafe { std::ptr::copy_nonoverlapping(img.px.as_ptr(), self.bits, img.px.len()) };
    }
}

impl Canvas {
    /// Copies `src` scaled to this canvas's size (smooth).
    #[allow(dead_code)]
    pub fn stretch_from(&mut self, src: &Canvas) {
        // SAFETY: both are valid memory DCs.
        unsafe {
            SetStretchBltMode(self.dc, HALFTONE as _);
            SetBrushOrgEx(self.dc, 0, 0, std::ptr::null_mut());
            StretchBlt(
                self.dc, 0, 0, self.w, self.h, src.dc, 0, 0, src.w, src.h, SRCCOPY,
            );
        }
    }

    /// Blends `src` (premultiplied alpha) over this canvas, scaled to cover it.
    #[allow(dead_code)]
    pub fn alpha_blend_from(&mut self, src: &Canvas) {
        let bf = BLENDFUNCTION {
            BlendOp: 0, // AC_SRC_OVER
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1, // AC_SRC_ALPHA
        };
        // SAFETY: both are valid memory DCs with 32-bit DIBs.
        unsafe {
            GdiAlphaBlend(
                self.dc, 0, 0, self.w, self.h, src.dc, 0, 0, src.w, src.h, bf,
            );
        }
    }
}

/// Scales everything drawn on `dc` afterwards by `s` (text stays sharp: it
/// is rasterised at the final size). `s == 1.0` resets.
#[allow(dead_code)]
pub fn set_scale(dc: HDC, s: f32) {
    let xf = XFORM {
        eM11: s,
        eM12: 0.0,
        eM21: 0.0,
        eM22: s,
        eDx: 0.0,
        eDy: 0.0,
    };
    // SAFETY: plain DC state changes.
    unsafe {
        SetGraphicsMode(dc, GM_ADVANCED as _);
        SetWorldTransform(dc, &xf);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: undo Canvas::new in reverse order.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap as HGDIOBJ);
            DeleteDC(self.dc);
        }
    }
}

fn draw(dc: HDC, font: HFONT, s: &str, r: Rect, rgb: u32, flags: u32) {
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
    // SAFETY: dc is a memory DC; the previous font is restored.
    unsafe {
        let old = SelectObject(dc, font as HGDIOBJ);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, colorref(rgb));
        DrawTextW(
            dc,
            buf.as_mut_ptr(),
            buf.len() as i32,
            &mut rc,
            flags | DT_NOPREFIX | DT_RTLREADING,
        );
        SelectObject(dc, old);
    }
}

/// One line of (logical-order) text, vertically centred; `align` is
/// DT_RIGHT / DT_CENTER / DT_LEFT.
pub fn text(dc: HDC, font: HFONT, s: &str, r: Rect, rgb: u32, align: u32) {
    draw(
        dc,
        font,
        s,
        r,
        rgb,
        align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

/// One line, shortened in the middle when it is a path.
pub fn path_text(dc: HDC, font: HFONT, s: &str, r: Rect, rgb: u32, align: u32) {
    draw(
        dc,
        font,
        s,
        r,
        rgb,
        align | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS,
    );
}

/// Wrapped paragraph from the top of `r`.
pub fn paragraph(dc: HDC, font: HFONT, s: &str, r: Rect, rgb: u32, align: u32) {
    draw(dc, font, s, r, rgb, align | DT_WORDBREAK | DT_END_ELLIPSIS);
}
