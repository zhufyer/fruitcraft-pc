//! UTF-16 helpers for Win32 calls.
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// NUL-terminated UTF-16 copy of `s`.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// NUL-terminated UTF-16 copy of an OS string (paths keep unpaired surrogates).
pub fn wide_os(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// UTF-16 without terminator (for DrawTextW with an explicit length).
pub fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
