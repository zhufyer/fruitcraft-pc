//! The debug workbench's data side (platform independent, unit tested):
//! the loopback bridge protocol with the bootstrap (`game/data/main.lua`),
//! the live request list, tables, console history, exports and the
//! three-column layout.
//!
//! Protocol: one JSON object per line over a TCP connection on 127.0.0.1.
//! The launcher listens on a random port and gives the game the port and a
//! random token (`FRUITCRAFT_DEVBRIDGE_PORT` / `_TOKEN`); the game's first
//! line must be `{"t":"hello","token":"<token>"}` or the connection is
//! dropped. Only debug mode starts the bridge.
//!
//! Server side the workbench is read-only: it only ever repeats the game's
//! own read requests (`READ_ENDPOINTS`), unchanged. The Lua console runs
//! code inside the local game process only; while console code runs, the
//! bootstrap refuses any request to an endpoint that is not on that list.
use crate::geom::Rect;
use crate::json::{self, Value};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

/// The game's own endpoints that only read (from Constants.lu). Everything
/// else (battles, purchases, rewards, tribe actions, ...) changes server state
/// and is never sent by the workbench.
pub const READ_ENDPOINTS: [&str; 18] = [
    "player/load",
    "player/getplayerinfo",
    "cards/cardsjsonexport",
    "cards/fruitsjsonexport",
    "cards/heroitemsjsonexport",
    "device/constants",
    "error/messages",
    "message/systemmessages",
    "store/getshopitems",
    "ranking/global",
    "ranking/league",
    "ranking/leaguehistory",
    "ranking/local",
    "ranking/rising",
    "ranking/tribe",
    "tribe/members",
    "tribe/find",
    "tribe/recommended",
];

/// Random 128-bit token as 32 hex digits (std's hasher keys come from the
/// operating system's random source).
pub fn new_token() -> String {
    let mut out = String::with_capacity(32);
    for i in 0..2u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i);
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        h.write_u128(t);
        h.write_usize(&out as *const String as usize);
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// `"..."` with JSON escapes.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// A command line for the game: `{"t":<kind>,"seq":n,<extra>}`.
pub fn command(kind: &str, seq: u64, fields: &[(&str, &str)]) -> String {
    let mut s = format!("{{\"t\":{},\"seq\":{seq}", esc(kind));
    for (k, v) in fields {
        s.push_str(&format!(",{}:{}", esc(k), esc(v)));
    }
    s.push_str("}\n");
    s
}

/// The hello line the game must send first; `None` for anything else.
pub fn hello_token(line: &str) -> Option<String> {
    let v = json::parse(line.trim()).ok()?;
    (v.get("t").str() == Some("hello"))
        .then(|| v.get("token").str().map(str::to_string))
        .flatten()
}

/// Constant-time comparison of the presented token.
pub fn token_ok(presented: &str, expected: &str) -> bool {
    let (a, b) = (presented.as_bytes(), expected.as_bytes());
    if a.len() != b.len() || b.is_empty() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// `https://host/api/player/load?x=1` -> `player/load` (the last two path
/// segments: that is how the game names its endpoints).
pub fn endpoint(url: &str) -> String {
    let no_query = url.split(['?', '#']).next().unwrap_or(url);
    let path = match no_query.find("://") {
        Some(i) => no_query[i + 3..]
            .find('/')
            .map(|j| &no_query[i + 3 + j..])
            .unwrap_or("/"),
        None => no_query,
    };
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    match segs.len() {
        0 => "/".into(),
        1 => segs[0].into(),
        n => format!("{}/{}", segs[n - 2], segs[n - 1]),
    }
}

/// A GET of a plain file (no query, a file extension): pictures, sounds and
/// the language / config .json files the game downloads. Same rule as the
/// game-side guard, which lets these through while the session is locked.
pub fn is_plain_file(url: &str, method: &str) -> bool {
    if !method.eq_ignore_ascii_case("GET") || url.contains('?') {
        return false;
    }
    let path = url.split('#').next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or("");
    let Some((_, ext)) = last.rsplit_once('.') else {
        return false;
    };
    const EXT: [&str; 14] = [
        "png", "jpg", "jpeg", "gif", "webp", "mp3", "ogg", "wav", "m4a", "ttf", "otf", "json",
        "txt", "zip",
    ];
    EXT.contains(&ext.to_ascii_lowercase().as_str())
}

pub fn is_read_endpoint(ep: &str) -> bool {
    READ_ENDPOINTS.contains(&ep.to_ascii_lowercase().as_str())
}

/// Kind badge of a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReqKind {
    /// One of the game's read endpoints.
    Read,
    /// The game changing its own state on the server (sent by the game itself).
    Write,
    /// Repeated by the workbench (read endpoints only).
    Replay,
    /// Refused by the read-only guard (not on the read list).
    Blocked,
    /// A plain file the game downloads (a picture, a language .json, ...).
    File,
}

impl ReqKind {
    pub fn label(self) -> &'static str {
        match self {
            ReqKind::Read => "READ",
            ReqKind::Write => "WRITE",
            ReqKind::Replay => "REPLAY",
            ReqKind::Blocked => "BLOCKED",
            ReqKind::File => "FILE",
        }
    }
}

/// The unmasked copy of a request the game sends when the workbench's
/// "show secrets" toggle asks for it (kept in memory only, never exported).
#[derive(Clone, Debug, Default)]
pub struct Revealed {
    pub url: String,
    pub req: Option<String>,
    pub res: Option<String>,
    pub req_headers: String,
    pub res_headers: String,
}

/// Which view the request detail shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DetailView {
    /// «متن ساده»: decoded request / answer (pretty JSON), parameters, headers.
    #[default]
    Plain,
    /// «خام»: what went over the wire, as it was.
    Raw,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub id: i64,
    pub time: String,
    pub method: String,
    pub url: String,
    pub endpoint: String,
    pub kind: ReqKind,
    pub status: Option<i64>,
    pub error: bool,
    pub ms: Option<i64>,
    pub bytes: Option<i64>,
    /// Raw (wire) bodies, secrets masked.
    pub req_body: String,
    pub res_body: String,
    /// Decoded bodies (the plain JSON before the game's encryption / after
    /// its decryption), real secrets masked; `None` when nothing was encoded.
    pub req_dec: Option<String>,
    pub res_dec: Option<String>,
    /// How the decoded text was captured (`xorEncrypt`, `xorDecrypt`, `handler`).
    pub req_via: String,
    pub res_via: String,
    pub req_headers: String,
    pub res_headers: String,
    pub revealed: Option<Revealed>,
}

/// `a=1&b=x%20y` -> [("a","1"), ("b","x y")] (percent-decoded, `+` as space).
pub fn form_pairs(s: &str) -> Vec<(String, String)> {
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (url_unescape(k, true), url_unescape(v, true))
        })
        .collect()
}

/// Percent-decoding (invalid escapes kept as they are).
pub fn url_unescape(s: &str, plus_space: bool) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'%' && i + 2 < b.len() {
            let h = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(v) = h {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if c == b'+' && plus_space { b' ' } else { c });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A body that is form fields (`k=v&k2=v2`) rather than JSON or text.
fn looks_form(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty()
        && !t.starts_with('{')
        && !t.starts_with('[')
        && !t.contains(char::is_whitespace)
        && t.split('&').all(|p| {
            p.split_once('=').is_some_and(|(k, _)| {
                !k.is_empty()
                    && k.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_-.[]%".contains(c))
            })
        })
}

impl Request {
    pub fn status_text(&self) -> String {
        match (self.kind, self.status) {
            (ReqKind::Blocked, _) => "—".into(),
            (_, None) => "…".into(),
            (_, Some(s)) if self.error => format!("{s} ERR"),
            (_, Some(s)) => s.to_string(),
        }
    }
    pub fn ms_text(&self) -> String {
        self.ms.map(|m| format!("{m}")).unwrap_or_default()
    }
    /// 0 = pending, 1 = ok (2xx), 2 = failed.
    pub fn health(&self) -> u8 {
        match self.status {
            _ if self.kind == ReqKind::Blocked => 2,
            None => 0,
            Some(s) if !self.error && (200..300).contains(&s) => 1,
            Some(_) => 2,
        }
    }
    /// True when the wire carried the game's encoded form (a decoded copy exists).
    pub fn decoded(&self) -> bool {
        self.req_dec.is_some() || self.res_dec.is_some()
    }
    fn head(&self, view: DetailView, url: &str) -> String {
        format!(
            "#{}  {} {}\r\n{}  ·  {}  ·  {} ms  ·  {} bytes on the wire  ·  {}\r\nview: {}\r\n",
            self.id,
            self.method,
            url,
            self.kind.label(),
            self.status_text(),
            self.ms_text(),
            self.bytes
                .map(|b| b.to_string())
                .unwrap_or_else(|| "?".into()),
            self.time,
            match view {
                DetailView::Plain => "متن ساده (decoded)",
                DetailView::Raw => "خام (raw wire)",
            }
        )
    }
    /// The request as readable text. `reveal` uses the unmasked copy when the
    /// game has sent it (local "show secrets").
    pub fn detail_view(&self, view: DetailView, reveal: bool) -> String {
        let rv = if reveal { self.revealed.as_ref() } else { None };
        let url = rv
            .map(|r| r.url.as_str())
            .filter(|u| !u.is_empty())
            .unwrap_or(&self.url);
        let mut s = self.head(view, url);
        if reveal {
            s.push_str(if rv.is_some() {
                "secrets: SHOWN (local only — not in exports)\r\n"
            } else {
                "secrets: asking the game…\r\n"
            });
        }
        let req_h = rv
            .map(|r| r.req_headers.as_str())
            .unwrap_or(&self.req_headers);
        let res_h = rv
            .map(|r| r.res_headers.as_str())
            .unwrap_or(&self.res_headers);
        if view == DetailView::Raw {
            section(&mut s, "request headers", req_h);
            s.push_str("\r\n── request body (raw wire) ──\r\n");
            s.push_str(if self.req_body.is_empty() {
                "(none)"
            } else {
                &self.req_body
            });
            s.push_str("\r\n");
            section(&mut s, "response headers", res_h);
            s.push_str("\r\n── response body (raw wire) ──\r\n");
            s.push_str(&self.raw_res_text());
            return s;
        }
        // plain: endpoint, query, form fields, headers, decoded bodies
        s.push_str(&format!("endpoint: {}\r\n", self.endpoint));
        if let Some((_, q)) = url.split_once('?') {
            let q = q.split('#').next().unwrap_or(q);
            let lines: Vec<String> = form_pairs(q)
                .iter()
                .map(|(k, v)| format!("{k} = {v}"))
                .collect();
            section(&mut s, "query", &lines.join("\n"));
        }
        let req_dec = rv
            .and_then(|r| r.req.clone())
            .or_else(|| self.req_dec.clone());
        if !self.req_body.is_empty() && looks_form(&self.req_body) {
            let lines: Vec<String> = form_pairs(&self.req_body)
                .iter()
                .map(|(k, v)| {
                    if k == "edata" && req_dec.is_some() {
                        format!("edata = ‹encrypted, {} chars — decoded below›", v.len())
                    } else if v.len() > 200 {
                        format!(
                            "{k} = {}… ({} chars)",
                            &v[..floor_boundary(v, 200)],
                            v.len()
                        )
                    } else {
                        format!("{k} = {v}")
                    }
                })
                .collect();
            section(&mut s, "form fields", &lines.join("\n"));
        }
        section(&mut s, "request headers", req_h);
        s.push_str("\r\n── request ");
        match (&req_dec, self.req_body.is_empty()) {
            (Some(d), _) => {
                s.push_str(&format!(
                    "(decoded JSON, via the game's {}) ──\r\n",
                    self.req_via
                ));
                s.push_str(&crlf(&pretty(d)));
            }
            (None, true) => s.push_str("──\r\n(no body)"),
            (None, false) if looks_form(&self.req_body) => {
                s.push_str("──\r\n(form fields above; nothing encoded)")
            }
            (None, false) => {
                s.push_str("(sent as plain text) ──\r\n");
                s.push_str(&crlf(&pretty(&self.req_body)));
            }
        }
        s.push_str("\r\n");
        section(&mut s, "response headers", res_h);
        s.push_str("\r\n── response ");
        let res_dec = rv
            .and_then(|r| r.res.clone())
            .or_else(|| self.res_dec.clone());
        match res_dec {
            Some(d) => {
                s.push_str(&format!(
                    "(decoded JSON, via the game's {}) ──\r\n",
                    self.res_via
                ));
                s.push_str(&crlf(&pretty(&d)));
            }
            None if self.res_body.is_empty() => {
                s.push_str("──\r\n");
                s.push_str(if self.status.is_none() {
                    "(waiting)"
                } else {
                    "(empty)"
                });
            }
            None if self.kind == ReqKind::File && !looks_text(&self.res_body) => {
                s.push_str("──\r\n");
                s.push_str(&format!(
                    "(a file, {} bytes — see «خام»)",
                    self.bytes.unwrap_or(0)
                ));
            }
            None if looks_text(&self.res_body) || self.req_dec.is_none() => {
                s.push_str("(sent as plain text, not encoded) ──\r\n");
                s.push_str(&crlf(&pretty(&self.res_body)));
            }
            None => {
                s.push_str("──\r\n(not decoded yet — the game's handler has not run; see «خام»)");
            }
        }
        s
    }
    fn raw_res_text(&self) -> String {
        if self.res_body.is_empty() {
            if self.status.is_none() {
                "(waiting)"
            } else {
                "(empty)"
            }
            .into()
        } else {
            crlf(&self.res_body)
        }
    }
    /// Plain view, secrets masked (the default).
    #[cfg(test)]
    pub fn detail(&self) -> String {
        self.detail_view(DetailView::Plain, false)
    }
}

/// JSON or readable words (not base64 cipher text, not binary).
fn looks_text(s: &str) -> bool {
    let t = s.trim_start();
    t.starts_with('{')
        || t.starts_with('[')
        || t.starts_with('"')
        || (t.contains(' ') && !t.contains('\u{fffd}'))
}

fn floor_boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn section(s: &mut String, title: &str, body: &str) {
    if body.trim().is_empty() {
        return;
    }
    s.push_str(&format!("\r\n── {title} ──\r\n"));
    s.push_str(&crlf(body));
    s.push_str("\r\n");
}

pub fn crlf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// The live request list (newest last), at most `MAX_REQUESTS`.
#[derive(Default)]
pub struct Requests {
    pub list: Vec<Request>,
}

pub const MAX_REQUESTS: usize = 2000;

impl Requests {
    /// Applies a `req` / `res` / `blocked` message. Returns the index changed.
    pub fn apply(&mut self, v: &Value) -> Option<usize> {
        let t = v.get("t").str()?;
        let id = v.get("id").int()?;
        match t {
            "req" | "blocked" => {
                let url = v.get("url").str().unwrap_or("").to_string();
                let ep = endpoint(&url);
                let kind = if t == "blocked" {
                    ReqKind::Blocked
                } else if v.get("replay").bool() == Some(true) {
                    ReqKind::Replay
                } else if is_read_endpoint(&ep) {
                    ReqKind::Read
                } else if is_plain_file(&url, v.get("method").str().unwrap_or("GET")) {
                    ReqKind::File
                } else {
                    ReqKind::Write
                };
                self.list.push(Request {
                    id,
                    time: v.get("time").str().unwrap_or("").to_string(),
                    method: v.get("method").str().unwrap_or("GET").to_ascii_uppercase(),
                    url,
                    endpoint: ep,
                    kind,
                    status: None,
                    error: false,
                    ms: None,
                    bytes: None,
                    req_body: v.get("body").str().unwrap_or("").to_string(),
                    res_body: String::new(),
                    req_dec: v.get("dec").str().map(str::to_string),
                    res_dec: None,
                    req_via: v.get("via").str().unwrap_or("").to_string(),
                    res_via: String::new(),
                    req_headers: v.get("headers").str().unwrap_or("").to_string(),
                    res_headers: String::new(),
                    revealed: None,
                });
                if self.list.len() > MAX_REQUESTS {
                    self.list.remove(0);
                }
                Some(self.list.len() - 1)
            }
            "res" => {
                let i = self.list.iter().rposition(|r| r.id == id)?;
                let r = &mut self.list[i];
                r.status = Some(v.get("status").int().unwrap_or(-1));
                r.error = v.get("error").bool() == Some(true);
                r.ms = v.get("ms").int();
                r.bytes = v.get("bytes").int();
                r.res_body = v.get("body").str().unwrap_or("").to_string();
                r.res_headers = v.get("headers").str().unwrap_or("").to_string();
                Some(i)
            }
            "resdec" => {
                let i = self.list.iter().rposition(|r| r.id == id)?;
                let r = &mut self.list[i];
                r.res_dec = v.get("body").str().map(str::to_string);
                r.res_via = v.get("via").str().unwrap_or("").to_string();
                Some(i)
            }
            "revealed" => {
                let i = self.list.iter().rposition(|r| r.id == id)?;
                if v.get("ok").bool() != Some(true) {
                    return None;
                }
                let s = |k: &str| v.get(k).str().unwrap_or("").to_string();
                self.list[i].revealed = Some(Revealed {
                    url: s("url"),
                    req: v.get("req").str().map(str::to_string),
                    res: v.get("res").str().map(str::to_string),
                    req_headers: s("reqh"),
                    res_headers: s("resh"),
                });
                Some(i)
            }
            _ => None,
        }
    }

    pub fn by_id(&self, id: i64) -> Option<&Request> {
        self.list.iter().rev().find(|r| r.id == id)
    }

    /// The newest request that has its answer (else the newest one).
    pub fn last(&self) -> Option<&Request> {
        self.list
            .iter()
            .rev()
            .find(|r| r.status.is_some())
            .or_else(|| self.list.last())
    }

    /// The console's `req` list: the newest `n` requests, one line each.
    pub fn summary(&self, n: usize) -> String {
        let start = self.list.len().saturating_sub(n);
        let mut s = String::new();
        for r in &self.list[start..] {
            s.push_str(&format!(
                "#{:<4} {}  {:<7} {:<5} {:<28} {:>6} {:>6}ms{}\r\n",
                r.id,
                r.time,
                r.kind.label(),
                r.method,
                r.endpoint,
                r.status_text(),
                r.ms_text(),
                if r.decoded() { "  ·decoded" } else { "" }
            ));
        }
        if s.is_empty() {
            s.push_str("(no requests yet)\r\n");
        }
        s
    }

    pub fn visible(&self, filter: &str) -> Vec<usize> {
        let f = filter.trim().to_lowercase();
        (0..self.list.len())
            .filter(|&i| {
                let r = &self.list[i];
                f.is_empty()
                    || r.url.to_lowercase().contains(&f)
                    || r.method.to_lowercase() == f
                    || r.kind.label().to_lowercase() == f
                    || r.status_text().contains(&f)
            })
            .collect()
    }

    pub fn to_json(&self) -> String {
        let items: Vec<String> = self
            .list
            .iter()
            .map(|r| {
                format!(
                    "{{\"id\":{},\"time\":{},\"kind\":{},\"method\":{},\"url\":{},\"endpoint\":{},\"status\":{},\"error\":{},\"ms\":{},\"bytes\":{},\"request\":{},\"response\":{},\"request_decoded\":{},\"response_decoded\":{},\"request_headers\":{},\"response_headers\":{}}}",
                    r.id,
                    esc(&r.time),
                    esc(r.kind.label()),
                    esc(&r.method),
                    esc(&r.url),
                    esc(&r.endpoint),
                    r.status.map(|s| s.to_string()).unwrap_or("null".into()),
                    r.error,
                    r.ms.map(|s| s.to_string()).unwrap_or("null".into()),
                    r.bytes.map(|s| s.to_string()).unwrap_or("null".into()),
                    esc(&r.req_body),
                    esc(&r.res_body),
                    r.req_dec.as_deref().map(esc).unwrap_or("null".into()),
                    r.res_dec.as_deref().map(esc).unwrap_or("null".into()),
                    esc(&r.req_headers),
                    esc(&r.res_headers)
                )
            })
            .collect();
        format!("[\n{}\n]\n", items.join(",\n"))
    }

    pub fn to_csv(&self) -> String {
        let rows: Vec<Vec<String>> = self
            .list
            .iter()
            .map(|r| {
                vec![
                    r.time.clone(),
                    r.kind.label().into(),
                    r.method.clone(),
                    r.endpoint.clone(),
                    r.status_text(),
                    r.ms_text(),
                    r.bytes.map(|b| b.to_string()).unwrap_or_default(),
                    r.url.clone(),
                ]
            })
            .collect();
        to_csv(
            &[
                "time", "type", "method", "endpoint", "status", "ms", "bytes", "url",
            ],
            &rows,
        )
    }
}

/// RFC 4180 CSV (CRLF, quoted when needed), with a UTF-8 BOM for Excel.
pub fn to_csv<S: AsRef<str>>(headers: &[S], rows: &[Vec<String>]) -> String {
    fn cell(s: &str) -> String {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
    let mut out = String::from("\u{feff}");
    out.push_str(
        &headers
            .iter()
            .map(|h| cell(h.as_ref()))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("\r\n");
    for r in rows {
        out.push_str(&r.iter().map(|c| cell(c)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

/// JSON text pretty-printed (2 spaces); anything else unchanged.
pub fn pretty(text: &str) -> String {
    let t = text.trim();
    if !(t.starts_with('{') || t.starts_with('[')) {
        return text.to_string();
    }
    match json::parse(t) {
        Ok(v) => {
            let mut out = String::new();
            write_pretty(&v, 0, &mut out);
            out
        }
        Err(_) => text.to_string(),
    }
}

pub fn write_pretty(v: &Value, depth: usize, out: &mut String) {
    let pad = |d: usize| "  ".repeat(d);
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => out.push_str(&num_text(*n)),
        Value::Str(s) => out.push_str(&esc(s)),
        Value::Arr(a) if a.is_empty() => out.push_str("[]"),
        Value::Obj(m) if m.is_empty() => out.push_str("{}"),
        Value::Arr(a) => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                write_pretty(x, depth + 1, out);
                if i + 1 < a.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        Value::Obj(m) => {
            out.push_str("{\n");
            let n = m.len();
            for (i, (k, x)) in m.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&esc(k));
                out.push_str(": ");
                write_pretty(x, depth + 1, out);
                if i + 1 < n {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
    }
}

pub fn num_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// Plain text of a cell value.
pub fn cell_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Num(n) => num_text(*n),
        Value::Str(s) => s.clone(),
        other => {
            let mut s = String::new();
            write_pretty(other, 0, &mut s);
            s.replace('\n', " ")
        }
    }
}

/// A table for the inspector: rows of text cells, an optional image (a path
/// relative to the game's data folder) per row.
#[derive(Clone, Debug, Default)]
pub struct Table {
    pub source: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub images: Vec<Option<String>>,
    pub note: String,
}

impl Table {
    /// From the game's `table` message: `{"columns":[..],"rows":[[..],..],"images":[..]}`.
    pub fn from_message(v: &Value) -> Table {
        let columns: Vec<String> = v.get("columns").arr().iter().map(cell_text).collect();
        let rows: Vec<Vec<String>> = v
            .get("rows")
            .arr()
            .iter()
            .map(|r| {
                let mut cells: Vec<String> = r.arr().iter().map(cell_text).collect();
                cells.resize(columns.len(), String::new());
                cells
            })
            .collect();
        let mut images: Vec<Option<String>> = v
            .get("images")
            .arr()
            .iter()
            .map(|x| x.str().filter(|s| !s.is_empty()).map(str::to_string))
            .collect();
        images.resize(rows.len(), None);
        Table {
            source: v.get("source").str().unwrap_or("").to_string(),
            columns,
            rows,
            images,
            note: v.get("note").str().unwrap_or("").to_string(),
        }
    }

    /// From an array of objects (profile-snapshot.json lists): the most common
    /// keys become columns; `image` / `icon` give the row picture.
    pub fn from_records(source: &str, items: &[Value]) -> Table {
        let mut count: Vec<(String, usize)> = Vec::new();
        for it in items {
            if let Value::Obj(m) = it {
                for k in m.keys() {
                    match count.iter_mut().find(|(c, _)| c == k) {
                        Some(e) => e.1 += 1,
                        None => count.push((k.clone(), 1)),
                    }
                }
            }
        }
        let first = ["id", "base_id", "key", "name", "level", "power", "count"];
        count.sort_by(|a, b| {
            let pa = first.iter().position(|f| *f == a.0).unwrap_or(99);
            let pb = first.iter().position(|f| *f == b.0).unwrap_or(99);
            pa.cmp(&pb).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0))
        });
        let columns: Vec<String> = count.into_iter().map(|(k, _)| k).take(16).collect();
        let mut t = Table {
            source: source.into(),
            columns: columns.clone(),
            ..Table::default()
        };
        for it in items {
            t.rows
                .push(columns.iter().map(|c| cell_text(it.get(c))).collect());
            t.images.push(
                it.get("icon")
                    .str()
                    .or(it.get("image").str())
                    .filter(|s| s.ends_with(".png"))
                    .map(str::to_string),
            );
        }
        t
    }

    /// Row order sorted by column `col` (numbers as numbers), filtered by
    /// `filter` (any cell contains it, case-insensitive).
    pub fn view(&self, col: Option<usize>, ascending: bool, filter: &str) -> Vec<usize> {
        let f = filter.trim().to_lowercase();
        let mut idx: Vec<usize> = (0..self.rows.len())
            .filter(|&i| f.is_empty() || self.rows[i].iter().any(|c| c.to_lowercase().contains(&f)))
            .collect();
        if let Some(c) = col.filter(|&c| c < self.columns.len()) {
            idx.sort_by(|&a, &b| {
                let (x, y) = (&self.rows[a][c], &self.rows[b][c]);
                let o = match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
                    (Ok(p), Ok(q)) => p.partial_cmp(&q).unwrap_or(std::cmp::Ordering::Equal),
                    (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                    (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                    _ => x.to_lowercase().cmp(&y.to_lowercase()),
                };
                if ascending {
                    o
                } else {
                    o.reverse()
                }
            });
        }
        idx
    }

    pub fn row_json(&self, i: usize) -> String {
        let mut s = String::from("{\n");
        let n = self.columns.len();
        for (k, c) in self.columns.iter().enumerate() {
            let v = self.rows[i].get(k).cloned().unwrap_or_default();
            s.push_str(&format!("  {}: {}", esc(c), json_scalar(&v)));
            if k + 1 < n {
                s.push(',');
            }
            s.push('\n');
        }
        if let Some(Some(img)) = self.images.get(i) {
            s.push_str(&format!("  // image: {img}\n"));
        }
        s.push('}');
        s
    }

    pub fn to_json(&self, order: &[usize]) -> String {
        let items: Vec<String> = order
            .iter()
            .map(|&i| {
                let cells: Vec<String> = self
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(k, c)| format!("{}:{}", esc(c), json_scalar(&self.rows[i][k])))
                    .collect();
                format!("{{{}}}", cells.join(","))
            })
            .collect();
        format!("[\n{}\n]\n", items.join(",\n"))
    }

    pub fn to_csv(&self, order: &[usize]) -> String {
        let rows: Vec<Vec<String>> = order.iter().map(|&i| self.rows[i].clone()).collect();
        to_csv(&self.columns, &rows)
    }
}

/// A cell as a JSON value: numbers and booleans stay bare.
fn json_scalar(s: &str) -> String {
    if s == "true" || s == "false" {
        return s.into();
    }
    if !s.is_empty()
        && s.trim() == s
        && s.parse::<f64>().is_ok_and(|n| n.is_finite())
        && !s.starts_with('+')
        && !(s.len() > 1 && s.starts_with('0') && !s.starts_with("0."))
    {
        return s.into();
    }
    esc(s)
}

/// Console history: newest last, no direct repeats, at most `MAX_HISTORY`.
#[derive(Default)]
pub struct History {
    pub items: Vec<String>,
    /// Browsing position (None = editing a new line).
    pub pos: Option<usize>,
}

pub const MAX_HISTORY: usize = 300;

impl History {
    pub fn push(&mut self, s: &str) {
        let s = s.trim_end();
        self.pos = None;
        if s.trim().is_empty() || self.items.last().is_some_and(|l| l == s) {
            return;
        }
        self.items.push(s.to_string());
        if self.items.len() > MAX_HISTORY {
            self.items.remove(0);
        }
    }
    pub fn older(&mut self) -> Option<&str> {
        if self.items.is_empty() {
            return None;
        }
        let p = match self.pos {
            None => self.items.len() - 1,
            Some(0) => 0,
            Some(p) => p - 1,
        };
        self.pos = Some(p);
        Some(&self.items[p])
    }
    pub fn newer(&mut self) -> Option<&str> {
        let p = self.pos? + 1;
        if p >= self.items.len() {
            self.pos = None;
            return Some("");
        }
        self.pos = Some(p);
        Some(&self.items[p])
    }
    /// One entry per line; newlines inside an entry as `\n`, backslashes doubled.
    pub fn serialize(&self) -> String {
        self.items
            .iter()
            .map(|s| {
                s.replace('\\', "\\\\")
                    .replace("\r\n", "\n")
                    .replace('\n', "\\n")
                    + "\n"
            })
            .collect()
    }
    pub fn parse(text: &str) -> History {
        let mut h = History::default();
        for line in text.lines() {
            let mut s = String::new();
            let mut it = line.chars();
            while let Some(c) = it.next() {
                if c == '\\' {
                    match it.next() {
                        Some('n') => s.push('\n'),
                        Some(x) => s.push(x),
                        None => s.push('\\'),
                    }
                } else {
                    s.push(c);
                }
            }
            h.push(&s);
        }
        h
    }
}

/// The identifier chain at the end of `text` that autocomplete works on
/// (`print(mainPlayer.go` -> `mainPlayer.go`).
pub fn completion_target(text: &str) -> &str {
    let start = text
        .char_indices()
        .rev()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_' || *c == '.' || *c == ':'))
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    &text[start..]
}

/// `text` with its completion target replaced by `choice` (a full chain or
/// the last segment).
pub fn apply_completion(text: &str, choice: &str) -> String {
    let target = completion_target(text);
    let head = &text[..text.len() - target.len()];
    let base = match target.rfind(['.', ':']) {
        Some(i) => &target[..=i],
        None => "",
    };
    let last = choice.rsplit(['.', ':']).next().unwrap_or(choice);
    format!("{head}{base}{last}")
}

/// Longest common prefix of the candidates (for Tab with several choices).
pub fn common_prefix(items: &[String]) -> String {
    let Some(first) = items.first() else {
        return String::new();
    };
    let mut n = first.len();
    for s in &items[1..] {
        n = n.min(
            first
                .char_indices()
                .zip(s.chars())
                .take_while(|((_, a), b)| a == b)
                .map(|((i, a), _)| i + a.len_utf8())
                .last()
                .unwrap_or(0),
        );
    }
    first[..n].to_string()
}

/// Console words the launcher itself answers (not sent to the game).
pub const LOCAL_COMMANDS: [&str; 4] = ["help", "clear", "history", "eval on"];

/// The built-in guide shown by `help` / the Help button.
/// A launcher word typed in the console that prints requests.
#[derive(Debug, PartialEq, Eq)]
pub enum ReqWord {
    /// `req`: the newest requests, one line each.
    List,
    /// `req <n>` / `req #<n>`: request n, decoded, with its answer.
    One(i64),
    /// `last`: the newest answered request, decoded, with its answer.
    Last,
}

pub fn req_word(input: &str) -> Option<ReqWord> {
    let t = input.trim();
    if t == "last" {
        return Some(ReqWord::Last);
    }
    if t == "req" || t == "reqs" {
        return Some(ReqWord::List);
    }
    let rest = t.strip_prefix("req ")?.trim().trim_start_matches('#');
    rest.parse::<i64>().ok().map(ReqWord::One)
}

pub const HELP: &str = "\
Fruitcraft PC · Lua console (debug mode only)
راهنمای کنسول Lua — فقط در حالت دیباگ

WHAT IT DOES
  Runs Lua inside YOUR local game process (Solar2D, Lua 5.1), nothing else.
  The connection is 127.0.0.1 only, with a random token for this session.
  Eval is OFF by default: debug.config  lua_console = 1  (or the button).

SERVER SIDE IS READ-ONLY
  The workbench never forges or changes requests. It only repeats the
  game's own READ endpoints (player/load, rankings, catalogs, ...) as the
  game sent them. Once Lua eval is on, the whole game session is locked
  read-only at the network layer until the game restarts: any request to
  another endpoint (battles, purchases, rewards, tribe actions, ...) is
  refused (BLOCKED), whether the console sent it, a game function it
  scheduled with a timer or listener, or the game itself. Uploads, chat
  publishing and new sockets to the server are refused too; pictures and
  the read endpoints still load.
  Changing values here changes only this running copy of the game; the
  server keeps its own state.
  سمت سرور فقط‌خواندنی است: هیچ درخواست جعلی، خرید یا جایزه فرستاده نمی‌شود.

KEYS
  Enter          run
  Shift+Enter    new line
  Up / Down      history
  Tab            complete names (mainPlayer.go…)
  Esc            close the completion list

INPUT
  An expression shows its value:      mainPlayer.gold
  Statements run as they are:         for k in pairs(Data) do print(k) end
  Assign to change a local value:     mainPlayer.name = \"test\"
  print() output appears here.

HELPERS
  dump(x [, depth])   readable view of a table (default depth 2)
  keys(t)             sorted keys of a table (and its class)
  scene()             current scene and overlay
  snapshot()          rewrite profile-snapshot.json now
  find(\"text\")        global / Data.* names containing text

LAUNCHER WORDS
  help · clear · history · eval on
  req            the newest requests with their numbers
  req <n>        request n in plain text: endpoint, parameters,
                 headers, decoded JSON request and answer
  last           the newest answered request, the same way

REQUESTS PANE
  The game encrypts its API traffic (edata=..., XOR + base64).
  «متن ساده» shows it decoded: captured before the game's own
  encryption and after its own decryption, pretty JSON.
  «خام» shows the raw wire bytes. Tokens, passwords, restore keys
  and device ids are masked; «Show secrets» reveals them locally.

USEFUL NAMES
  mainPlayer          the parsed player (cards, heroSet, achievements, …)
  Data.BaseCards      card catalog
  Data.BaseFruits     fruits
  Data.BaseAchievements  achievements
  composer            scenes
";

/// Re-flows `text` so no line is wider than `cols` characters (the console
/// uses a monospace font), breaking at spaces. A continuation line keeps the
/// original indent, or hangs under the description of an aligned
/// `name    description` line, so the help stays readable in a narrow column.
pub fn wrap_to(text: &str, cols: usize) -> String {
    let cols = cols.max(20);
    let mut out = String::new();
    for line in text.split('\n') {
        wrap_line(line.trim_end_matches('\r'), cols, &mut out);
    }
    out.pop();
    out
}

fn wrap_line(line: &str, cols: usize, out: &mut String) {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= cols {
        out.push_str(line);
        out.push('\n');
        return;
    }
    let indent = chars.iter().take_while(|c| **c == ' ').count();
    // an aligned description: the first run of 2+ spaces after the indent
    let mut hang = indent + 2;
    let mut gap = None;
    let mut i = indent;
    while i + 1 < chars.len() {
        if chars[i] == ' ' && chars[i + 1] == ' ' && i > indent {
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if j < chars.len() {
                hang = j;
                gap = Some(i);
            }
            break;
        }
        i += 1;
    }
    let longest = chars[hang.min(chars.len())..]
        .split(|c| *c == ' ')
        .map(|w| w.len())
        .max()
        .unwrap_or(0);
    if hang > cols * 2 / 3 || hang + longest > cols {
        // the description column is too far right for this width: the
        // name keeps its own line and the description goes below it
        if let Some(g) = gap.filter(|&g| g <= cols) {
            out.extend(chars[..g].iter());
            out.push('\n');
            let below: String = std::iter::repeat(' ')
                .take(indent + 2)
                .chain(chars[hang..].iter().copied())
                .collect();
            wrap_line(&below, cols, out);
            return;
        }
        hang = (indent + 2).min(cols / 2);
    }
    let mut rest: &[char] = &chars;
    let mut first = true;
    while !rest.is_empty() {
        let lead = if first { 0 } else { hang };
        let room = cols - lead;
        let (piece, next): (&[char], &[char]) = if rest.len() <= room {
            (rest, &[])
        } else {
            // last space that fits (not inside the leading indent)
            let floor = if first { indent + 1 } else { 1 };
            match (floor..=room).rev().find(|&k| rest[k] == ' ') {
                Some(k) => {
                    let mut end = k;
                    while end > 0 && rest[end - 1] == ' ' {
                        end -= 1;
                    }
                    let mut start = k;
                    while start < rest.len() && rest[start] == ' ' {
                        start += 1;
                    }
                    (&rest[..end], &rest[start..])
                }
                None => (&rest[..room], &rest[room..]),
            }
        };
        out.extend(std::iter::repeat(' ').take(lead));
        out.extend(piece.iter());
        out.push('\n');
        rest = next;
        first = false;
    }
}

/// The workbench's three columns: left (console) : center (game) : right
/// (inspector) = 18 : 50 : 18 of the room left after four even gutters.
pub fn columns(client: Rect, gutter: i32, top: i32) -> (Rect, Rect, Rect) {
    let h = (client.h - top - gutter).max(40);
    let avail = (client.w - 4 * gutter).max(60);
    let side = avail * 18 / 86;
    let center = avail - 2 * side;
    let y = client.y + top;
    let left = Rect::new(client.x + gutter, y, side, h);
    let mid = Rect::new(left.x + side + gutter, y, center, h);
    let right = Rect::new(mid.x + center + gutter, y, side, h);
    (left, mid, right)
}

/// The biggest `aw:ah` rectangle centered in `area`.
pub fn fit_aspect(area: Rect, aw: u32, ah: u32) -> Rect {
    if aw == 0 || ah == 0 || area.w <= 0 || area.h <= 0 {
        return area;
    }
    let (aw, ah) = (aw as i64, ah as i64);
    let (mut w, mut h) = (area.w as i64, area.w as i64 * ah / aw);
    if h > area.h as i64 {
        h = area.h as i64;
        w = area.h as i64 * aw / ah;
    }
    let (w, h) = (w as i32, h as i32);
    Rect::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_hex() {
        let a = new_token();
        let b = new_token();
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert!(token_ok(&a, &a.clone()));
        assert!(!token_ok(&b, &a));
        assert!(!token_ok("", ""));
        assert!(!token_ok(&a[..31], &a));
    }

    #[test]
    fn hello_line() {
        assert_eq!(
            hello_token("{\"t\":\"hello\",\"token\":\"abc\"}\n").as_deref(),
            Some("abc")
        );
        assert_eq!(hello_token("{\"t\":\"eval\",\"token\":\"abc\"}"), None);
        assert_eq!(hello_token("GET / HTTP/1.1"), None);
    }

    #[test]
    fn commands_are_one_json_line() {
        let c = command("eval", 7, &[("code", "print(\"a\")\nreturn 1")]);
        assert!(c.ends_with('\n') && c.matches('\n').count() == 1);
        let v = json::parse(c.trim()).unwrap();
        assert_eq!(v.get("t").str(), Some("eval"));
        assert_eq!(v.get("seq").int(), Some(7));
        assert_eq!(v.get("code").str(), Some("print(\"a\")\nreturn 1"));
    }

    #[test]
    fn endpoints_and_read_list() {
        assert_eq!(
            endpoint("https://iran.fruitcraft.ir/player/load?x=1"),
            "player/load"
        );
        assert_eq!(
            endpoint("https://global.fruitcraft.co/api/v2/ranking/global"),
            "ranking/global"
        );
        assert_eq!(endpoint("http://h"), "/");
        assert!(is_plain_file(
            "https://h/i18n/fa-IR/BaseFruitLanguage.json",
            "GET"
        ));
        assert!(is_plain_file("https://h/config.json", "get"));
        assert!(!is_plain_file("https://h/config.json", "POST"));
        assert!(!is_plain_file("https://h/store/buy.png?x=1", "GET"));
        assert!(!is_plain_file("https://h/player/turnthewheel", "GET"));
        assert!(is_read_endpoint("player/load"));
        assert!(is_read_endpoint("Ranking/League"));
        for w in [
            "store/buygoldpack",
            "player/turnthewheel",
            "battle/battle",
            "payment/purchase",
            "player/claimadvertismentreward",
            "tribe/donate",
            "cards/enhance",
        ] {
            assert!(!is_read_endpoint(w), "{w} must not be on the read list");
        }
    }

    #[test]
    fn requests_pair_up_and_export() {
        let mut r = Requests::default();
        let a = json::parse(r#"{"t":"req","id":1,"time":"10:00:00.100","method":"post","url":"https://h/player/load","body":"{\"a\":1}"}"#).unwrap();
        let b = json::parse(r#"{"t":"res","id":1,"status":200,"ms":120,"bytes":5,"body":"{\"ok\":true,\"n\":[1,2]}"}"#).unwrap();
        let c = json::parse(
            r#"{"t":"req","id":2,"method":"POST","url":"https://h/store/buygoldpack"}"#,
        )
        .unwrap();
        let d = json::parse(
            r#"{"t":"blocked","id":3,"method":"POST","url":"https://h/player/turnthewheel"}"#,
        )
        .unwrap();
        assert_eq!(r.apply(&a), Some(0));
        assert_eq!(r.apply(&b), Some(0));
        r.apply(&c);
        r.apply(&d);
        assert_eq!(r.list[0].kind, ReqKind::Read);
        assert_eq!(r.list[0].method, "POST");
        assert_eq!(r.list[0].health(), 1);
        assert_eq!(r.list[1].kind, ReqKind::Write);
        assert_eq!(r.list[1].health(), 0);
        assert_eq!(r.list[2].kind, ReqKind::Blocked);
        assert_eq!(r.list[2].health(), 2);
        let det = r.list[0].detail();
        assert!(
            det.contains("\"ok\": true")
                && det.contains("── response (sent as plain text, not encoded) ──")
        );
        assert_eq!(r.visible("buygold"), vec![1]);
        assert_eq!(r.visible("blocked"), vec![2]);
        assert!(json::parse(&r.to_json()).is_ok());
        let csv = r.to_csv();
        assert!(csv.starts_with('\u{feff}'));
        assert_eq!(csv.lines().count(), 4);
    }

    #[test]
    fn encoded_traffic_shows_decoded_and_raw() {
        let mut r = Requests::default();
        let q = json::parse(r#"{"t":"req","id":7,"time":"10:00:00.100","method":"POST","url":"https://h/player/load?lang=fa&x=a%20b","body":"edata=QUJD%2BZQ%3D%3D&version=2","dec":"{\"udid\":\"***\",\"client\":\"iOS\"}","via":"xorEncrypt","headers":"Content-Type: application/x-www-form-urlencoded\nCookie: sid=***"}"#).unwrap();
        let a = json::parse(r#"{"t":"res","id":7,"status":200,"ms":88,"bytes":12,"body":"WkFCQ0RFRkc=","headers":"Server: nginx"}"#).unwrap();
        let d = json::parse(r#"{"t":"resdec","id":7,"via":"xorDecrypt","body":"{\"status\":true,\"data\":{\"avatar_id\":3,\"restore_key\":\"***\"}}"}"#).unwrap();
        r.apply(&q);
        r.apply(&a);
        let before = r.list[0].detail();
        assert!(before.contains("not decoded yet"), "{before}");
        assert_eq!(r.apply(&d), Some(0));
        let req = &r.list[0];
        assert!(req.decoded());
        let plain = req.detail_view(DetailView::Plain, false);
        for want in [
            "#7  POST https://h/player/load?lang=fa&x=a%20b",
            "endpoint: player/load",
            "lang = fa",
            "x = a b",
            "edata = ‹encrypted",
            "version = 2",
            "Cookie: sid=***",
            "request (decoded JSON, via the game's xorEncrypt)",
            "\"client\": \"iOS\"",
            "response (decoded JSON, via the game's xorDecrypt)",
            "\"avatar_id\": 3",
            "Server: nginx",
            "88 ms",
        ] {
            assert!(plain.contains(want), "plain view lacks {want}:\n{plain}");
        }
        assert!(!plain.contains("WkFCQ0RFRkc="));
        let raw = req.detail_view(DetailView::Raw, false);
        assert!(raw.contains("edata=QUJD%2BZQ%3D%3D&version=2") && raw.contains("WkFCQ0RFRkc="));
        assert!(!raw.contains("avatar_id"));
        assert_ne!(plain, raw);
        // show secrets: the unmasked copy only when asked, never exported
        let asking = req.detail_view(DetailView::Plain, true);
        assert!(asking.contains("asking the game"));
        let v = json::parse(r#"{"t":"revealed","id":7,"ok":true,"url":"https://h/player/load?lang=fa","req":"{\"udid\":\"DEV-1\"}","res":"{\"data\":{\"restore_key\":\"RK-77\"}}","reqh":"Cookie: sid=S-9","resh":""}"#).unwrap();
        assert_eq!(r.apply(&v), Some(0));
        let shown = r.list[0].detail_view(DetailView::Plain, true);
        assert!(
            shown.contains("DEV-1")
                && shown.contains("RK-77")
                && shown.contains("sid=S-9")
                && shown.contains("SHOWN")
        );
        assert!(!r.list[0]
            .detail_view(DetailView::Plain, false)
            .contains("RK-77"));
        let ex = r.to_json();
        let parsed = json::parse(&ex).unwrap();
        let e0 = &parsed.arr()[0];
        assert!(e0
            .get("response_decoded")
            .str()
            .unwrap()
            .contains("avatar_id"));
        assert!(!e0.get("response").str().unwrap().contains("avatar_id"));
        assert!(!ex.contains("RK-77") && !ex.contains("DEV-1"));
        assert!(r.summary(5).contains("#7") && r.summary(5).contains("decoded"));
        assert_eq!(r.last().map(|x| x.id), Some(7));
    }

    #[test]
    fn console_request_words_and_forms() {
        assert_eq!(req_word("req"), Some(ReqWord::List));
        assert_eq!(req_word(" req 12 "), Some(ReqWord::One(12)));
        assert_eq!(req_word("req #3"), Some(ReqWord::One(3)));
        assert_eq!(req_word("last"), Some(ReqWord::Last));
        assert_eq!(req_word("req x"), None);
        assert_eq!(req_word("required = 1"), None);
        assert_eq!(req_word("mainPlayer.last"), None);
        assert_eq!(
            form_pairs("a=1&b=x%2By+z&c="),
            vec![
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "x+y z".to_string()),
                ("c".to_string(), String::new())
            ]
        );
        assert_eq!(url_unescape("%E2%9C%93%", false), "✓%");
        assert!(looks_form("edata=Q%3D&version=2"));
        assert!(!looks_form("{\"a\":1}"));
        assert!(!looks_form("hello world"));
    }

    #[test]
    fn pretty_json() {
        assert_eq!(
            pretty("{\"b\":[1,2],\"a\":{}}"),
            "{\n  \"a\": {},\n  \"b\": [\n    1,\n    2\n  ]\n}"
        );
        assert_eq!(pretty("not json"), "not json");
        assert_eq!(pretty("{broken"), "{broken");
    }

    #[test]
    fn tables_sort_filter_export() {
        let v = json::parse(r#"{"t":"table","source":"Data.BaseCards","columns":["id","name","power"],"rows":[[2,"Apple",30],[10,"Banana",5],[1,"cherry, red",100]],"images":["Assets-SD/Cards/fruits/apple.png","",null]}"#).unwrap();
        let t = Table::from_message(&v);
        assert_eq!(t.rows.len(), 3);
        assert_eq!(
            t.images[0].as_deref(),
            Some("Assets-SD/Cards/fruits/apple.png")
        );
        assert_eq!(t.images[1], None);
        assert_eq!(t.view(Some(0), true, ""), vec![2, 0, 1]);
        assert_eq!(t.view(Some(2), false, ""), vec![2, 0, 1]);
        assert_eq!(t.view(Some(1), true, ""), vec![0, 1, 2]);
        assert_eq!(t.view(None, true, "an"), vec![1]);
        let j = t.to_json(&[0, 2]);
        let parsed = json::parse(&j).unwrap();
        assert_eq!(parsed.arr()[0].get("power").int(), Some(30));
        assert_eq!(parsed.arr()[1].get("name").str(), Some("cherry, red"));
        assert!(t.to_csv(&[2]).contains("\"cherry, red\""));
        assert!(t.row_json(0).contains("\"name\": \"Apple\""));
    }

    #[test]
    fn tables_from_snapshot_records() {
        let v = json::parse(r#"[{"name":"A","icon":"Assets-SD/Cards/x.png","count":2,"base_id":5},{"name":"B","count":1,"base_id":6,"extra":true}]"#).unwrap();
        let t = Table::from_records("snapshot.cards", v.arr());
        assert_eq!(t.columns[0], "base_id");
        assert_eq!(t.columns[1], "name");
        assert_eq!(
            t.rows[1][t.columns.iter().position(|c| c == "extra").unwrap()],
            "true"
        );
        assert_eq!(t.images[0].as_deref(), Some("Assets-SD/Cards/x.png"));
    }

    #[test]
    fn json_scalars() {
        assert_eq!(json_scalar("12"), "12");
        assert_eq!(json_scalar("1.5"), "1.5");
        assert_eq!(json_scalar("007"), "\"007\"");
        assert_eq!(json_scalar("true"), "true");
        assert_eq!(json_scalar(""), "\"\"");
        assert_eq!(json_scalar("inf"), "\"inf\"");
    }

    #[test]
    fn history_browse_and_persist() {
        let mut h = History::default();
        h.push("a");
        h.push("a");
        h.push("b\nc");
        h.push("  ");
        assert_eq!(h.items, vec!["a", "b\nc"]);
        assert_eq!(h.older(), Some("b\nc"));
        assert_eq!(h.older(), Some("a"));
        assert_eq!(h.older(), Some("a"));
        assert_eq!(h.newer(), Some("b\nc"));
        assert_eq!(h.newer(), Some(""));
        assert_eq!(h.newer(), None);
        let h2 = History::parse(&h.serialize());
        assert_eq!(h2.items, h.items);
        let mut h3 = History::parse("x\\\\n\n");
        assert_eq!(h3.items, vec!["x\\n"]);
        assert_eq!(h3.older(), Some("x\\n"));
    }

    #[test]
    fn completion_helpers() {
        assert_eq!(completion_target("print(mainPlayer.go"), "mainPlayer.go");
        assert_eq!(completion_target("x = Data.Base"), "Data.Base");
        assert_eq!(completion_target("mainP"), "mainP");
        assert_eq!(completion_target("a + "), "");
        assert_eq!(
            apply_completion("print(mainPlayer.go", "gold"),
            "print(mainPlayer.gold"
        );
        assert_eq!(
            apply_completion("x = Data.Base", "Data.BaseCards"),
            "x = Data.BaseCards"
        );
        assert_eq!(apply_completion("mainP", "mainPlayer"), "mainPlayer");
        assert_eq!(apply_completion("obj:ge", "getName"), "obj:getName");
        assert_eq!(
            common_prefix(&["gold".into(), "goldBuilding".into()]),
            "gold"
        );
        assert_eq!(common_prefix(&["a".into(), "b".into()]), "");
        assert_eq!(common_prefix(&[]), "");
    }

    #[test]
    fn layout_columns_and_aspect() {
        let (l, c, r) = columns(Rect::new(0, 0, 1920, 1040), 16, 56);
        assert_eq!(l.x, 16);
        assert_eq!(c.x, l.x + l.w + 16);
        assert_eq!(r.x, c.x + c.w + 16);
        assert_eq!(r.x + r.w + 16, 1920);
        assert_eq!(l.w, r.w);
        // the 18 : 50 : 18 proportions of the design
        assert!((c.w as f64 / l.w as f64 - 50.0 / 18.0).abs() < 0.05);
        assert_eq!(l.y, 56);
        assert_eq!(l.y + l.h, 1040 - 16);
        let g = fit_aspect(Rect::new(100, 50, 1000, 900), 1280, 720);
        assert_eq!((g.w, g.h), (1000, 562));
        assert_eq!(g.x, 100);
        assert_eq!(g.y, 50 + (900 - 562) / 2);
        let g2 = fit_aspect(Rect::new(0, 0, 1000, 300), 16, 9);
        assert_eq!((g2.w, g2.h), (533, 300));
        assert_eq!(g2.x, (1000 - 533) / 2);
    }

    #[test]
    fn help_wraps_to_the_column() {
        for cols in [20, 28, 36, 44, 60] {
            let w = wrap_to(HELP, cols);
            for l in w.lines() {
                assert!(l.chars().count() <= cols, "{cols}: {l:?}");
            }
            // nothing lost: the same text in the same order (a name longer
            // than the column is cut, never dropped)
            let ink = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            assert_eq!(ink(&w), ink(HELP), "{cols}");
            if cols >= 28 {
                let words = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
                assert_eq!(words(&w), words(HELP), "{cols}");
            }
        }
        // wide enough: unchanged
        assert_eq!(wrap_to(HELP, 200), HELP);
        // an aligned line hangs under its description
        let w = wrap_to(
            "  dump(x [, depth])   readable view of a table (default depth 2)",
            44,
        );
        let lines: Vec<&str> = w.lines().collect();
        assert_eq!(lines[0], "  dump(x [, depth])   readable view of a");
        assert!(
            lines[1].starts_with(&format!("{}table", " ".repeat(22))),
            "{w}"
        );
        // a description too far right moves below its name
        let w = wrap_to(
            "  Statements run as they are:         for k in pairs(Data) do print(k) end",
            42,
        );
        assert_eq!(
            w,
            "  Statements run as they are:\n    for k in pairs(Data) do print(k) end"
        );
        // a plain paragraph line keeps its indent + 2
        let w = wrap_to(
            "  The connection is 127.0.0.1 only, with a random token",
            30,
        );
        assert!(w.lines().skip(1).all(|l| l.starts_with("    ")), "{w}");
    }

    #[test]
    fn help_states_the_rules() {
        assert!(HELP.contains("READ-ONLY"));
        assert!(HELP.contains("127.0.0.1"));
        assert!(HELP.contains("OFF by default"));
        assert!(HELP.contains("BLOCKED"));
        assert!(HELP.contains("until the game restarts"));
    }
}
