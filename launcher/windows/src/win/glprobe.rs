//! Asks the system OpenGL driver what it offers, the same way the Solar2D
//! runtime does (legacy pixel format + `wglCreateContext` on a window).
use super::wide::wide;
use crate::graphics::GlInfo;
use std::ffi::CStr;
use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use windows_sys::Win32::Graphics::OpenGL::{
    glGetString, wglCreateContext, wglDeleteContext, wglMakeCurrent, ChoosePixelFormat,
    SetPixelFormat, GL_RENDERER, GL_VENDOR, GL_VERSION, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW,
    PFD_MAIN_PLANE, PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};

/// `None` when no OpenGL context can be created at all.
pub fn probe() -> Option<GlInfo> {
    let class = wide("STATIC");
    let title = wide("Fruitcraft GL probe");
    // SAFETY: a hidden, never-shown child-less popup of a system class.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            64,
            64,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        return None;
    }
    // SAFETY: our window.
    let dc = unsafe { GetDC(hwnd) };
    let info = if dc.is_null() {
        None
    } else {
        // SAFETY: dc belongs to our window and is released below.
        let info = unsafe { query(dc) };
        // SAFETY: as above.
        unsafe { ReleaseDC(hwnd, dc) };
        info
    };
    // SAFETY: our window.
    unsafe { DestroyWindow(hwnd) };
    info
}

/// # Safety
/// `dc` must be a valid window device context.
unsafe fn query(dc: windows_sys::Win32::Graphics::Gdi::HDC) -> Option<GlInfo> {
    // SAFETY: all-zero is a valid PIXELFORMATDESCRIPTOR.
    let mut pfd: PIXELFORMATDESCRIPTOR = unsafe { std::mem::zeroed() };
    pfd.nSize = std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16;
    pfd.nVersion = 1;
    pfd.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
    pfd.iPixelType = PFD_TYPE_RGBA;
    pfd.cColorBits = 24;
    pfd.cDepthBits = 16;
    pfd.iLayerType = PFD_MAIN_PLANE as u8;
    // SAFETY: valid dc and descriptor.
    let format = unsafe { ChoosePixelFormat(dc, &pfd) };
    // SAFETY: as above.
    if format == 0 || unsafe { SetPixelFormat(dc, format, &pfd) } == 0 {
        return None;
    }
    // SAFETY: the dc has a pixel format now.
    let ctx = unsafe { wglCreateContext(dc) };
    if ctx.is_null() {
        return None;
    }
    // SAFETY: context and dc are ours; the context is released before returning.
    let info = unsafe {
        if wglMakeCurrent(dc, ctx) == 0 {
            None
        } else {
            let info = GlInfo {
                version: gl_string(GL_VERSION),
                renderer: gl_string(GL_RENDERER),
                vendor: gl_string(GL_VENDOR),
            };
            wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
            Some(info)
        }
    };
    // SAFETY: not current any more.
    unsafe { wglDeleteContext(ctx) };
    info
}

/// # Safety
/// An OpenGL context must be current on this thread.
unsafe fn gl_string(name: u32) -> String {
    // SAFETY: the caller guarantees a current context.
    let p = unsafe { glGetString(name) };
    if p.is_null() {
        return String::new();
    }
    // SAFETY: OpenGL returns a NUL-terminated static string.
    unsafe { CStr::from_ptr(p as *const std::ffi::c_char) }
        .to_string_lossy()
        .into_owned()
}
