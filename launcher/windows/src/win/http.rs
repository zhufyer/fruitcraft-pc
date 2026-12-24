//! Plain HTTP(S) GET through WinHTTP (system proxy, system TLS, redirects
//! followed) for the auto-update: the manifest into memory, the setup into a
//! file with progress and size / SHA-256 checks.
use super::wide::wide;
use crate::logf;
use crate::update::{self, Asset, Sha256};
use std::ffi::c_void;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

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

struct Response {
    _session: Handle,
    _connect: Handle,
    req: Handle,
    status: u32,
    length: Option<u64>,
}

fn query_number(req: &Handle, what: u32) -> Option<u32> {
    let mut v: u32 = 0;
    let mut len = 4u32;
    // SAFETY: valid request handle, a u32 buffer of the given length.
    let ok = unsafe {
        WinHttpQueryHeaders(
            req.0,
            what | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut v as *mut u32 as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(v)
}

fn open(url: &str, timeout_ms: i32) -> Result<Response, String> {
    let (secure, host, port, path) = update::split_url(url).ok_or("bad URL")?;
    let agent = wide(concat!("FruitcraftPC-Launcher/", env!("CARGO_PKG_VERSION")));
    let mut session = Handle(std::ptr::null_mut());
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
            session = Handle(h);
            break;
        }
    }
    if session.0.is_null() {
        return Err("WinHttpOpen failed".into());
    }
    // SAFETY: valid session handle.
    unsafe {
        WinHttpSetTimeouts(
            session.0,
            timeout_ms,
            timeout_ms,
            timeout_ms,
            timeout_ms * 3,
        )
    };
    let host_w = wide(&host);
    // SAFETY: valid session handle, NUL-terminated host.
    let connect = Handle(unsafe { WinHttpConnect(session.0, host_w.as_ptr(), port, 0) });
    if connect.0.is_null() {
        return Err(format!("cannot connect to {host}:{port}"));
    }
    let verb = wide("GET");
    let path_w = wide(&path);
    // SAFETY: valid connect handle; null version/referrer/accept types are allowed.
    let req = Handle(unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            if secure { WINHTTP_FLAG_SECURE } else { 0 },
        )
    });
    if req.0.is_null() {
        return Err("WinHttpOpenRequest failed".into());
    }
    let headers = wide("Cache-Control: no-cache\r\n");
    // SAFETY: valid request handle; headers NUL-terminated (length -1 = up to NUL).
    let sent =
        unsafe { WinHttpSendRequest(req.0, headers.as_ptr(), u32::MAX, std::ptr::null(), 0, 0, 0) };
    if sent == 0 {
        return Err(format!("no answer from {host} (send)"));
    }
    // SAFETY: valid request handle; reserved argument must be null.
    if unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) } == 0 {
        return Err(format!("no answer from {host}"));
    }
    let status = query_number(&req, WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
    let length = query_number(&req, WINHTTP_QUERY_CONTENT_LENGTH).map(u64::from);
    Ok(Response {
        _session: session,
        _connect: connect,
        req,
        status,
        length,
    })
}

fn read_chunk(r: &Response, buf: &mut [u8]) -> Result<usize, String> {
    let mut n = 0u32;
    // SAFETY: valid request handle; buf is writable for its length.
    let ok = unsafe {
        WinHttpReadData(
            r.req.0,
            buf.as_mut_ptr() as *mut c_void,
            buf.len() as u32,
            &mut n,
        )
    };
    if ok == 0 {
        return Err("download interrupted".into());
    }
    Ok(n as usize)
}

/// GET into memory (small files: the manifest), at most `max` bytes.
pub fn get_text(url: &str, max: usize, timeout_ms: i32) -> Result<String, String> {
    let r = open(url, timeout_ms)?;
    if r.status != 200 {
        return Err(format!("HTTP {}", r.status));
    }
    let mut out = Vec::new();
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        let n = read_chunk(&r, &mut buf)?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        if out.len() > max {
            return Err("answer too large".into());
        }
    }
    String::from_utf8(out).map_err(|_| "answer is not UTF-8".into())
}

/// Downloads `asset` into `dir` (trying its URLs in order) and checks size
/// and SHA-256. `progress(done, total)` is called as data arrives; `cancel`
/// stops it. Returns the verified file.
pub fn download(
    asset: &Asset,
    dir: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64, usize),
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let dest = dir.join(&asset.file_name);
    let part = dir.join(format!("{}.part", asset.file_name));
    let mut last_err = String::from("no download URL");
    for (i, url) in asset.urls.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        logf!("update: downloading {url} (mirror {})", i + 1);
        progress(0, asset.size, i);
        match fetch_to(url, &part, asset, cancel, |d| progress(d, asset.size, i)) {
            Ok(sha) if sha == asset.sha256 => {
                let _ = std::fs::remove_file(&dest);
                std::fs::rename(&part, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
                logf!(
                    "update: {} verified (sha256 {sha}, {} bytes)",
                    dest.display(),
                    asset.size
                );
                return Ok(dest);
            }
            Ok(sha) => {
                last_err = format!("SHA-256 mismatch from {url}: {sha} != {}", asset.sha256);
                logf!("update: {last_err}");
            }
            Err(e) => {
                last_err = format!("{url}: {e}");
                logf!("update: {last_err}");
            }
        }
        let _ = std::fs::remove_file(&part);
    }
    Err(last_err)
}

fn fetch_to(
    url: &str,
    part: &Path,
    asset: &Asset,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<String, String> {
    let r = open(url, 15_000)?;
    if r.status != 200 {
        return Err(format!("HTTP {}", r.status));
    }
    if let Some(len) = r.length {
        if len != asset.size {
            return Err(format!("size {len} != {}", asset.size));
        }
    }
    let mut f = std::fs::File::create(part).map_err(|e| format!("{}: {e}", part.display()))?;
    let mut sha = Sha256::default();
    let mut done = 0u64;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let n = read_chunk(&r, &mut buf)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > asset.size {
            return Err("more data than announced".into());
        }
        sha.update(&buf[..n]);
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        progress(done);
    }
    f.flush().map_err(|e| e.to_string())?;
    if done != asset.size {
        return Err(format!("got {done} of {} bytes", asset.size));
    }
    Ok(sha.hex())
}
