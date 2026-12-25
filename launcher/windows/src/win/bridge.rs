//! The workbench's end of the loopback bridge (see `devbridge.rs`): a TCP
//! listener on 127.0.0.1 with a random port, one game connection at a time,
//! accepted only after the hello line carries this session's token. Every
//! later line is posted to the workbench window as a boxed `String`.
use crate::devbridge;
use crate::logf;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddrV4, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Longest line accepted from the game (a big table or response body).
const MAX_LINE: u64 = 48 * 1024 * 1024;

pub struct Bridge {
    pub port: u16,
    pub token: String,
    stream: Arc<Mutex<Option<TcpStream>>>,
}

impl Bridge {
    /// Listens on 127.0.0.1:<random>; lines go to `hwnd` as `msg` with a
    /// `Box<String>` in LPARAM, connection changes as `msg` with WPARAM 1
    /// (connected) / 2 (closed) and LPARAM 0.
    pub fn start(hwnd: HWND, msg: u32) -> std::io::Result<Bridge> {
        let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let token = devbridge::new_token();
        let stream: Arc<Mutex<Option<TcpStream>>> = Arc::new(Mutex::new(None));
        let shared = stream.clone();
        let expected = token.clone();
        let target = hwnd as isize;
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let Ok(s) = conn else { continue };
                let loopback = s.peer_addr().map(|a| a.ip().is_loopback()).unwrap_or(false);
                if !loopback {
                    let _ = s.shutdown(Shutdown::Both);
                    continue;
                }
                let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
                let Ok(read_half) = s.try_clone() else {
                    continue;
                };
                let mut reader = BufReader::new(read_half.take(MAX_LINE));
                let mut first = String::new();
                let ok = reader.read_line(&mut first).is_ok()
                    && devbridge::hello_token(&first)
                        .is_some_and(|t| devbridge::token_ok(&t, &expected));
                if !ok {
                    logf!("bridge: refused a connection without this session's token");
                    let _ = s.shutdown(Shutdown::Both);
                    continue;
                }
                // no read timeout from here on: the 10 s limit was only for the
                // hello line. Set it on the reading handle too (a cloned socket
                // kept the timeout on Windows and dropped a quiet game after 10 s).
                let _ = s.set_read_timeout(None);
                let _ = reader.get_ref().get_ref().set_read_timeout(None);
                let _ = s.set_nodelay(true);
                if let Ok(mut g) = shared.lock() {
                    if let Some(old) = g.take() {
                        let _ = old.shutdown(Shutdown::Both);
                    }
                    *g = s.try_clone().ok();
                }
                logf!("bridge: game connected (token ok)");
                post(target, msg, 1, Box::new(first));
                loop {
                    reader.get_mut().set_limit(MAX_LINE);
                    // bytes, not read_line: one stray non-UTF-8 byte in an answer
                    // must not drop the connection
                    let mut buf = Vec::new();
                    match reader.read_until(b'\n', &mut buf) {
                        Ok(0) => break,
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                            ) && buf.is_empty() =>
                        {
                            continue
                        }
                        Err(_) => break,
                        Ok(_) => {
                            let line = String::from_utf8_lossy(&buf).into_owned();
                            if !line.ends_with('\n') {
                                // over MAX_LINE: drop the connection
                                logf!("bridge: line too long, closing");
                                break;
                            }
                            post(target, msg, 0, Box::new(line));
                        }
                    }
                }
                if let Ok(mut g) = shared.lock() {
                    *g = None;
                }
                logf!("bridge: game connection closed");
                post(target, msg, 2, Box::default());
            }
        });
        logf!("bridge: listening on 127.0.0.1:{port}");
        Ok(Bridge {
            port,
            token,
            stream,
        })
    }

    /// Sends one command line; false when the game is not connected.
    pub fn send(&self, line: &str) -> bool {
        let Ok(mut g) = self.stream.lock() else {
            return false;
        };
        match g.as_mut() {
            Some(s) => s.write_all(line.as_bytes()).is_ok(),
            None => false,
        }
    }
}

// a thin pointer through LPARAM: the String must be boxed
#[allow(clippy::box_collection)]
fn post(target: isize, msg: u32, w: usize, payload: Box<String>) {
    let p = Box::into_raw(payload);
    // SAFETY: the window takes ownership of the box (Box::from_raw in its
    // handler); when the post fails it is reclaimed here.
    unsafe {
        if PostMessageW(target as HWND, msg, w, p as isize) == 0 {
            drop(Box::from_raw(p));
        }
    }
}
