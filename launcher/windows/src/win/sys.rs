//! Small OS services: single-instance mutex, time zone, work area.
use super::wide::wide;
use crate::layout::Rect;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, RECT,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

/// Held for the lifetime of the launcher; a second launcher sees it.
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    pub fn acquire() -> Option<SingleInstance> {
        let name = wide("Local\\FruitcraftPC.Launcher");
        // SAFETY: name is NUL-terminated and outlives the call.
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if h.is_null() {
            return Some(SingleInstance(h)); // cannot tell: do not block the player
        }
        // SAFETY: plain FFI call.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: h is a valid handle we own.
            unsafe { CloseHandle(h) };
            return None;
        }
        Some(SingleInstance(h))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: we own the handle.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Is the PC clock on Iran Standard Time (UTC+03:30)? This is what the game's
/// own config.lu looks at.
pub fn clock_in_iran() -> bool {
    // SAFETY: zeroed POD struct filled by the API.
    let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: tz is a valid out pointer.
    let r = unsafe { GetTimeZoneInformation(&mut tz) };
    r != u32::MAX && crate::server::is_iran_bias(tz.Bias)
}

/// Desktop work area (screen minus task bar).
pub fn work_area() -> Rect {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: r is a valid RECT out pointer.
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
    if ok == 0 || r.right - r.left < 320 || r.bottom - r.top < 240 {
        return Rect::new(0, 0, 1280, 720);
    }
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}
