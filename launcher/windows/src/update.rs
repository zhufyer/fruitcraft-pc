//! Launcher auto-update (0.2.2): the release manifest, version comparison,
//! download-mirror order and SHA-256 verification. Platform independent and
//! unit-tested; the download itself is `win/http.rs`, the dialog `win/ui.rs`.
//!
//! The manifest (`latest.json`, served by the project website):
//! ```text
//! {"version":"0.2.2","channel":"pre-release","notes_fa":"...","published_at":"...",
//!  "windows":{"setup_url":"https://dev.staffwind.ir/dl/fruitcraft-pc/v0.2.2/fruitcraft-v0.2.2-setup.exe",
//!             "setup_fallback_url":"https://github.com/.../fruitcraft-v0.2.2-setup.exe",
//!             "sha256":"...","size":123,
//!             "zip_url":"...","zip_fallback_url":"...","zip_sha256":"...","zip_size":456},
//!  "linux":{"zip_url":"...","zip_fallback_url":"...","sha256":"...","size":789}}
//! ```
//! The site's `/dl/` proxy comes first (it is reachable from Iran when GitHub
//! is slow or blocked); the GitHub release URL is the fallback. A file is only
//! used when its size and SHA-256 match the manifest.
use crate::json;

/// Where the launcher looks for the manifest (`FRUITCRAFT_UPDATE_URL`
/// overrides it; CI points it at a local server, "off" disables checks).
pub const MANIFEST_URL: &str = "https://dev.staffwind.ir/fruitcraft-pc/latest.json";
pub const GITHUB_RELEASES: &str = "https://github.com/zhufyer/fruitcraft-pc/releases/download";
/// Largest download accepted (the setup is ~250 MB).
pub const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asset {
    /// Download URLs in the order to try (site mirror, then GitHub).
    pub urls: Vec<String>,
    pub sha256: String,
    pub size: u64,
    pub file_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub channel: String,
    pub notes_fa: String,
    pub published_at: String,
    pub setup: Option<Asset>,
    pub windows_zip: Option<Asset>,
    pub linux_zip: Option<Asset>,
}

/// Version numbers as integers ("v0.2.10-beta" -> [0, 2, 10]).
pub fn version_parts(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+', ' '])
        .next()
        .unwrap_or("")
        .split('.')
        .map(|p| {
            p.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect()
}

/// Is `candidate` a newer version than `current`?
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (mut a, mut b) = (version_parts(candidate), version_parts(current));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

fn hex64(s: &str) -> Option<String> {
    let s = s.trim().to_ascii_lowercase();
    (s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())).then_some(s)
}

fn https_or_local(u: &str) -> bool {
    u.starts_with("https://")
        || u.starts_with("http://127.0.0.1")
        || u.starts_with("http://localhost")
}

fn file_name_of(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let name = path.rsplit('/').next().unwrap_or("");
    let safe: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c))
        .collect();
    if safe.is_empty() || safe.starts_with('.') {
        "fruitcraft-update.bin".into()
    } else {
        safe
    }
}

fn asset(
    v: &json::Value,
    url_key: &str,
    fallback_key: &str,
    sha_key: &str,
    size_key: &str,
    version: &str,
) -> Option<Asset> {
    let primary = v
        .get(url_key)
        .str()
        .map(str::trim)
        .filter(|u| https_or_local(u))?;
    let sha256 = hex64(v.get(sha_key).str()?)?;
    let size = v.get(size_key).int().filter(|n| *n > 0)? as u64;
    if size > MAX_DOWNLOAD {
        return None;
    }
    let file_name = file_name_of(primary);
    let mut urls = vec![primary.to_string()];
    let fallback = v
        .get(fallback_key)
        .str()
        .map(str::trim)
        .filter(|u| https_or_local(u))
        .map(String::from)
        .unwrap_or_else(|| format!("{GITHUB_RELEASES}/v{version}/{file_name}"));
    if fallback != primary {
        urls.push(fallback);
    }
    Some(Asset {
        urls,
        sha256,
        size,
        file_name,
    })
}

pub fn parse(text: &str) -> Result<Manifest, String> {
    let v = json::parse(text)?;
    let version = v
        .get("version")
        .text()
        .map(|s| s.trim().trim_start_matches(['v', 'V']).to_string())
        .filter(|s| !version_parts(s).iter().all(|p| *p == 0))
        .ok_or("manifest without a version")?;
    let w = v.get("windows");
    let l = v.get("linux");
    Ok(Manifest {
        channel: v.get("channel").text().unwrap_or_default(),
        notes_fa: v.get("notes_fa").text().unwrap_or_default(),
        published_at: v.get("published_at").text().unwrap_or_default(),
        setup: asset(
            w,
            "setup_url",
            "setup_fallback_url",
            "sha256",
            "size",
            &version,
        ),
        windows_zip: asset(
            w,
            "zip_url",
            "zip_fallback_url",
            "zip_sha256",
            "zip_size",
            &version,
        ),
        linux_zip: asset(l, "zip_url", "zip_fallback_url", "sha256", "size", &version),
        version,
    })
}

/// The manifest URL to use: `FRUITCRAFT_UPDATE_URL` when set, else the site.
/// None when update checks are switched off that way ("off" / "0").
pub fn manifest_url(env: Option<&str>) -> Option<String> {
    match env.map(str::trim) {
        Some("") | None => Some(MANIFEST_URL.to_string()),
        Some(v) if v.eq_ignore_ascii_case("off") || v == "0" => None,
        Some(v) => Some(v.to_string()),
    }
}

/// The notes as lines for the dialog (blank lines dropped, at most `max`).
pub fn note_lines(notes: &str, max: usize) -> Vec<String> {
    notes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(max)
        .map(String::from)
        .collect()
}

/// `https://host[:port]/path` -> (secure, host, port, path-with-query).
pub fn split_url(url: &str) -> Option<(bool, String, u16, String)> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.strip_prefix("http://")?),
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok()?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return None;
    }
    Some((secure, host.to_string(), port, path.to_string()))
}

// ------------------------------------------------------------------ SHA-256

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Streaming SHA-256 (FIPS 180-4).
#[derive(Clone)]
pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    len: usize,
    total: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Sha256 {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            len: 0,
            total: 0,
        }
    }
}

impl Sha256 {
    fn block(&mut self, b: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, c) in b.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b2, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b2) ^ (a & c) ^ (b2 & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b2;
            b2 = a;
            a = t1.wrapping_add(t2);
        }
        for (s, v) in self.h.iter_mut().zip([a, b2, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total += data.len() as u64;
        if self.len > 0 {
            let take = (64 - self.len).min(data.len());
            self.buf[self.len..self.len + take].copy_from_slice(&data[..take]);
            self.len += take;
            data = &data[take..];
            if self.len == 64 {
                let b = self.buf;
                self.block(&b);
                self.len = 0;
            }
        }
        while data.len() >= 64 {
            let mut b = [0u8; 64];
            b.copy_from_slice(&data[..64]);
            self.block(&b);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.len = data.len();
        }
    }

    pub fn hex(mut self) -> String {
        let bits = self.total.wrapping_mul(8);
        let mut pad = vec![0x80u8];
        let rem = (self.total as usize + 1) % 64;
        let zeros = if rem <= 56 { 56 - rem } else { 120 - rem };
        pad.extend(std::iter::repeat(0).take(zeros));
        pad.extend_from_slice(&bits.to_be_bytes());
        let total = self.total;
        self.update(&pad);
        self.total = total;
        self.h.iter().map(|w| format!("{w:08x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(b: &[u8]) -> String {
        let mut h = Sha256::default();
        h.update(b);
        h.hex()
    }

    #[test]
    fn sha256_vectors() {
        assert_eq!(
            sha(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // streaming in odd pieces = one shot
        let data: Vec<u8> = (0..10_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut h = Sha256::default();
        for c in data.chunks(97) {
            h.update(c);
        }
        assert_eq!(h.hex(), sha(&data));
        let mut a = Sha256::default();
        a.update(&[b'a'; 1_000_000]);
        assert_eq!(
            a.hex(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn versions() {
        assert!(is_newer("0.2.3", "0.2.2"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("0.2.2.1", "0.2.2"));
        assert!(!is_newer("0.2.2", "0.2.2"));
        assert!(!is_newer("0.2.1", "0.2.2"));
        assert!(!is_newer("v0.2.2-beta", "0.2.2"));
        assert_eq!(version_parts("v1.2.30-rc1"), vec![1, 2, 30]);
    }

    #[test]
    fn manifest() {
        let sha = "ab".repeat(32);
        let text = format!(
            r#"{{"version":"v0.2.3","channel":"pre-release","notes_fa":"خط ۱\n\nخط ۲","published_at":"2026-12-24",
            "windows":{{"setup_url":"https://dev.staffwind.ir/dl/fruitcraft-pc/v0.2.3/fruitcraft-v0.2.3-setup.exe",
                        "sha256":"{sha}","size":1000,
                        "zip_url":"http://127.0.0.1:8765/fruitcraft-v0.2.3-windows.zip",
                        "zip_fallback_url":"https://example.org/w.zip","zip_sha256":"{sha}","zip_size":"20"}},
            "linux":{{"zip_url":"http://evil.example/x.zip","sha256":"{sha}","size":5}}}}"#
        );
        let m = parse(&text).unwrap();
        assert_eq!(m.version, "0.2.3");
        let s = m.setup.unwrap();
        assert_eq!(s.file_name, "fruitcraft-v0.2.3-setup.exe");
        assert_eq!(s.size, 1000);
        assert_eq!(
            s.urls,
            vec![
                "https://dev.staffwind.ir/dl/fruitcraft-pc/v0.2.3/fruitcraft-v0.2.3-setup.exe"
                    .to_string(),
                format!("{GITHUB_RELEASES}/v0.2.3/fruitcraft-v0.2.3-setup.exe"),
            ]
        );
        let z = m.windows_zip.unwrap();
        assert_eq!(z.urls[1], "https://example.org/w.zip");
        assert_eq!(z.size, 20);
        assert_eq!(m.linux_zip, None, "plain http to another host is refused");
        assert_eq!(note_lines(&m.notes_fa, 5), vec!["خط ۱", "خط ۲"]);
        assert!(parse(r#"{"windows":{}}"#).is_err());
        let bad = text.replace(&sha, "zz");
        assert_eq!(parse(&bad).unwrap().setup, None);
    }

    #[test]
    fn urls_and_names() {
        assert_eq!(manifest_url(None).as_deref(), Some(MANIFEST_URL));
        assert_eq!(manifest_url(Some("off")), None);
        assert_eq!(
            manifest_url(Some("http://127.0.0.1:1/latest.json")).as_deref(),
            Some("http://127.0.0.1:1/latest.json")
        );
        assert_eq!(file_name_of("https://x/a/../b%20c.exe?x=1"), "b20c.exe");
        assert_eq!(file_name_of("https://x/"), "fruitcraft-update.bin");
        assert_eq!(
            split_url("https://dev.staffwind.ir/fruitcraft-pc/latest.json?x=1"),
            Some((
                true,
                "dev.staffwind.ir".into(),
                443,
                "/fruitcraft-pc/latest.json?x=1".into()
            ))
        );
        assert_eq!(
            split_url("http://127.0.0.1:8765"),
            Some((false, "127.0.0.1".into(), 8765, "/".into()))
        );
        assert_eq!(split_url("ftp://x/y"), None);
        assert_eq!(split_url("https://u@x/y"), None);
    }
}
