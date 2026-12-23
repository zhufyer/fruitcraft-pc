//! Persian message boxes: right-to-left reading order (MB_RTLREADING |
//! MB_RIGHT) and Persian button captions (set from a one-shot CBT hook,
//! because MessageBoxW always uses the Windows UI language for its buttons).
use super::wide::wide;
use crate::strings;
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetDlgItem, MessageBoxW, SetWindowTextW, SetWindowsHookExW,
    UnhookWindowsHookEx, HCBT_ACTIVATE, HHOOK, IDCANCEL, IDNO, IDOK, IDYES, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_RIGHT, MB_RTLREADING, MB_SETFOREGROUND,
    MB_TOPMOST, MB_YESNO, MESSAGEBOX_STYLE, WH_CBT,
};

thread_local! {
    static HOOK: Cell<HHOOK> = const { Cell::new(std::ptr::null_mut()) };
    static LABELS: RefCell<Vec<(i32, String)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn cbt_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HCBT_ACTIVATE as i32 {
        let dialog = wparam as HWND;
        LABELS.with(|labels| {
            for (id, text) in labels.borrow().iter() {
                // SAFETY: dialog is the message box being activated.
                let ctl = unsafe { GetDlgItem(dialog, *id) };
                if !ctl.is_null() {
                    let w = wide(text);
                    // SAFETY: ctl is a live child window, w is NUL-terminated.
                    unsafe { SetWindowTextW(ctl, w.as_ptr()) };
                }
            }
        });
        let hook = HOOK.with(|h| h.replace(std::ptr::null_mut()));
        if !hook.is_null() {
            // SAFETY: hook was installed by this thread.
            unsafe { UnhookWindowsHookEx(hook) };
        }
    }
    // SAFETY: forwarding to the next hook is always valid.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

fn message_box(
    owner: HWND,
    text: &str,
    style: MESSAGEBOX_STYLE,
    labels: Vec<(i32, String)>,
) -> i32 {
    LABELS.with(|l| *l.borrow_mut() = labels);
    // SAFETY: installing a thread-local CBT hook with a valid procedure.
    let hook = unsafe {
        SetWindowsHookExW(
            WH_CBT,
            Some(cbt_proc),
            std::ptr::null_mut(),
            GetCurrentThreadId(),
        )
    };
    HOOK.with(|h| h.set(hook));
    let mut style = style | MB_RTLREADING | MB_RIGHT | MB_SETFOREGROUND;
    if owner.is_null() {
        style |= MB_TOPMOST;
    }
    let t = wide(text);
    let c = wide(strings::APP);
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let r = unsafe { MessageBoxW(owner, t.as_ptr(), c.as_ptr(), style) };
    let left = HOOK.with(|h| h.replace(std::ptr::null_mut()));
    if !left.is_null() {
        // SAFETY: the box never activated; remove our hook.
        unsafe { UnhookWindowsHookEx(left) };
    }
    r
}

fn ok_label() -> Vec<(i32, String)> {
    vec![
        (IDOK, strings::BTN_OK.into()),
        (IDCANCEL, strings::BTN_CANCEL.into()),
    ]
}

pub fn info(owner: HWND, text: &str) {
    message_box(owner, text, MB_OK | MB_ICONINFORMATION, ok_label());
}

pub fn warning(owner: HWND, text: &str) {
    message_box(owner, text, MB_OK | MB_ICONWARNING, ok_label());
}

pub fn error(owner: HWND, text: &str) {
    message_box(owner, text, MB_OK | MB_ICONERROR, ok_label());
}

/// Yes/No question with custom captions; true = yes.
pub fn confirm(owner: HWND, text: &str, yes: &str, no: &str) -> bool {
    let r = message_box(
        owner,
        text,
        MB_YESNO | MB_ICONWARNING,
        vec![(IDYES, yes.into()), (IDNO, no.into())],
    );
    r == IDYES
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Info,
    Error,
}

pub fn show(owner: HWND, kind: Kind, text: &str) {
    match kind {
        Kind::Info => info(owner, text),
        Kind::Error => error(owner, text),
    }
}
