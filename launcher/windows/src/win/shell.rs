//! Clipboard, Explorer and the file dialogs.
use super::wide::{wide, wide_os};
use crate::logf;
use crate::strings;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CF_UNICODETEXT: u32 = 13;

/// Puts `text` on the clipboard.
pub fn copy_text(owner: HWND, text: &str) -> bool {
    let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = data.len() * 2;
    // SAFETY: standard clipboard sequence; the memory belongs to the
    // clipboard once SetClipboardData succeeds, otherwise we free it.
    unsafe {
        if OpenClipboard(owner) == 0 {
            return false;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let mut ok = false;
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
                GlobalUnlock(mem);
                ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
            }
            if !ok {
                GlobalFree(mem);
            }
        }
        CloseClipboard();
        ok
    }
}

/// Opens a text file in Notepad (debug.config).
pub fn edit_text(path: &Path) {
    let verb = wide("open");
    let app = wide("notepad.exe");
    let p = wide(&format!("\"{}\"", path.display()));
    // SAFETY: NUL-terminated strings that outlive the call.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            app.as_ptr(),
            p.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    logf!("notepad {} -> {}", path.display(), r as isize);
}

/// Opens a folder in Explorer.
pub fn open(path: &Path) {
    let verb = wide("open");
    let p = wide_os(path.as_os_str());
    // SAFETY: NUL-terminated strings that outlive the call.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            p.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    logf!("open {} -> {}", path.display(), r as isize);
}

fn filter(name: &str, ext: &str) -> Vec<u16> {
    let mut f: Vec<u16> = name.encode_utf16().collect();
    f.push(0);
    f.extend(format!("*.{ext}").encode_utf16());
    f.extend([0, 0]);
    f
}

fn dialog(owner: HWND, save: bool, suggested: &str) -> Option<PathBuf> {
    dialog_for(
        owner,
        save,
        suggested,
        strings::BACKUP_FILTER_NAME,
        "fcbackup",
    )
}

/// Save dialog for any file type (the debug console saves `.log` files).
pub fn save_file_dialog_for(
    owner: HWND,
    suggested: &str,
    name: &str,
    ext: &str,
) -> Option<PathBuf> {
    dialog_for(owner, true, suggested, name, ext)
}

fn dialog_for(
    owner: HWND,
    save: bool,
    suggested: &str,
    name: &str,
    ext_name: &str,
) -> Option<PathBuf> {
    let mut buf = vec![0u16; 1024];
    for (i, c) in suggested.encode_utf16().take(1000).enumerate() {
        buf[i] = c;
    }
    let filter = filter(name, ext_name);
    let ext = wide(ext_name);
    // SAFETY: zeroed POD, then the fields the dialog needs; all buffers
    // outlive the modal call.
    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrDefExt = ext.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
        let ok = if save {
            ofn.Flags |= OFN_OVERWRITEPROMPT;
            GetSaveFileNameW(&mut ofn)
        } else {
            ofn.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut ofn)
        };
        if ok == 0 {
            return None;
        }
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

pub fn save_file_dialog(owner: HWND, suggested: &str) -> Option<PathBuf> {
    dialog(owner, true, suggested)
}

pub fn open_file_dialog(owner: HWND) -> Option<PathBuf> {
    dialog(owner, false, "")
}
