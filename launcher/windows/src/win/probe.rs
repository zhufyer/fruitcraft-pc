//! Server reachability: a real HTTPS request through WinHTTP (system proxy,
//! system TLS), bounded by WinHTTP's own timeouts. Any HTTP answer, even an
//! error status, means the host is up; only a failed connection or handshake
//! counts as unreachable.
use super::wide::wide;
use crate::logf;
use crate::server::Server;
use std::ffi::c_void;
use std::time::Instant;
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
};

/// WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY (Windows 8.1+).
const ACCESS_AUTOMATIC_PROXY: u32 = 4;

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a WinHTTP handle we opened.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn open_session() -> Option<Handle> {
    let agent = wide(concat!("FruitcraftPC-Launcher/", env!("CARGO_PKG_VERSION")));
    for access in [ACCESS_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY] {
        // SAFETY: agent is NUL-terminated; null proxy name/bypass are allowed.
        let h = unsafe {
            WinHttpOpen(
                agent.as_ptr(),
                access,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        if !h.is_null() {
            return Some(Handle(h));
        }
    }
    None
}

/// Does `host` answer HTTPS within roughly `timeout_ms`?
pub fn https_reachable(host: &str, timeout_ms: i32) -> bool {
    let started = Instant::now();
    let ok = request(host, timeout_ms);
    logf!(
        "probe https://{host}/ -> {} in {} ms",
        if ok { "reachable" } else { "NO ANSWER" },
        started.elapsed().as_millis()
    );
    ok
}

fn request(host: &str, timeout_ms: i32) -> bool {
    let Some(session) = open_session() else {
        return false;
    };
    // SAFETY: valid session handle.
    unsafe { WinHttpSetTimeouts(session.0, timeout_ms, timeout_ms, timeout_ms, timeout_ms) };
    let host_w = wide(host);
    // SAFETY: valid session handle, NUL-terminated host.
    let connect = Handle(unsafe { WinHttpConnect(session.0, host_w.as_ptr(), 443, 0) });
    if connect.0.is_null() {
        return false;
    }
    let verb = wide("HEAD");
    let path = wide("/");
    // SAFETY: valid connect handle; null version/referrer/accept types are allowed.
    let req = Handle(unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if req.0.is_null() {
        return false;
    }
    // SAFETY: valid request handle, no extra headers or body.
    let sent = unsafe { WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) };
    if sent == 0 {
        return false;
    }
    // SAFETY: valid request handle; reserved argument must be null.
    unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) != 0 }
}

/// Probes both servers in parallel (for the Auto choice).
pub fn probe_both(timeout_ms: i32) -> (bool, bool) {
    std::thread::scope(|s| {
        let iran = s.spawn(|| https_reachable(Server::Iran.host(), timeout_ms));
        let global = s.spawn(|| https_reachable(Server::Global.host(), timeout_ms));
        (iran.join().unwrap_or(false), global.join().unwrap_or(false))
    })
}
