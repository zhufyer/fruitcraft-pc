//! A profile's game account, read from the game's own local files (nothing
//! here talks to a server):
//!
//! * `game.txt` (written by the bootstrap in `game/data/main.lua`) names the
//!   profile's save folder and the device id the game uses for it
//! * `settings.txt` in the save folder is the game's settings JSON; its
//!   `restoreKey` is the account recovery code the game shows in its own
//!   settings ("restore" in the original game)
//! * a backup (`*.fcbackup`) holds the save folder's small files (settings,
//!   cookies, device id, ...). Restoring writes them into the profile's
//!   `import\` folder; the bootstrap moves them in at the next game start.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// File name of the per-profile device id kept by the bootstrap.
pub const DEVICE_FILE: &str = "fruitcraft-pc-device.txt";
/// Biggest single file a backup takes (the account files are a few KB; the
/// big caches are left out).
pub const MAX_BACKUP_FILE: u64 = 4 * 1024 * 1024;
const MAGIC: &str = "FRUITCRAFT-PC-BACKUP 1";

/// What the game reported about a profile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub folder: Option<PathBuf>,
    pub device: Option<String>,
}

pub fn read_game_info(file: &Path) -> GameInfo {
    let mut info = GameInfo::default();
    let Ok(text) = fs::read_to_string(file) else {
        return info;
    };
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            if v.is_empty() || v == "nil" {
                continue;
            }
            match k.trim() {
                "folder" => info.folder = Some(PathBuf::from(v)),
                "device" => info.device = Some(v.to_string()),
                _ => {}
            }
        }
    }
    info
}

/// The account as far as the local files tell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub folder: Option<PathBuf>,
    pub device: Option<String>,
    pub restore_key: Option<String>,
}

pub fn read_account(info: &GameInfo) -> Account {
    let mut acc = Account {
        folder: info.folder.clone(),
        device: info.device.clone(),
        restore_key: None,
    };
    if let Some(folder) = &info.folder {
        if let Ok(text) = fs::read_to_string(folder.join("settings.txt")) {
            acc.restore_key = json_string_field(&text, "restoreKey");
        }
        if let Ok(id) = fs::read_to_string(folder.join(DEVICE_FILE)) {
            let id = id.trim();
            if !id.is_empty() {
                acc.device = Some(id.to_string());
            }
        }
    }
    acc
}

/// Value of `"key": "..."` or `"key": 123` in a flat JSON text.
pub fn json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut from = 0;
    while let Some(pos) = json[from..].find(&needle) {
        let after = from + pos + needle.len();
        let rest = json[after..].trim_start();
        if let Some(rest) = rest.strip_prefix(':') {
            let rest = rest.trim_start();
            if let Some(body) = rest.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = body.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => return (!out.is_empty()).then_some(out),
                        '\\' => match chars.next() {
                            Some('n') => out.push('\n'),
                            Some('t') => out.push('\t'),
                            Some('u') => {
                                let hex: String = chars.by_ref().take(4).collect();
                                if let Some(ch) =
                                    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                                {
                                    out.push(ch);
                                }
                            }
                            Some(other) => out.push(other),
                            None => return None,
                        },
                        c => out.push(c),
                    }
                }
                return None;
            }
            let token: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
                .collect();
            return (!token.is_empty() && token != "null").then_some(token);
        }
        from = after;
    }
    None
}

/// The files of one profile's save, as stored in a backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub name: String,
    pub files: Vec<(String, Vec<u8>)>,
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
        && !name.starts_with(".fruitcraft-write-test")
}

/// Collects the account files of a save folder (top level only: the image
/// caches in sub folders are downloaded again by the game).
pub fn collect(folder: &Path, name: &str) -> io::Result<Backup> {
    let mut files = Vec::new();
    for e in fs::read_dir(folder)?.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        let fname = e.file_name().to_string_lossy().to_string();
        if !meta.is_file() || meta.len() > MAX_BACKUP_FILE || !safe_name(&fname) {
            continue;
        }
        if fname.ends_with(".log") || fname.ends_with(".old") {
            continue;
        }
        files.push((fname, fs::read(e.path())?));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    if files.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no account files"));
    }
    Ok(Backup {
        name: name.to_string(),
        files,
    })
}

pub fn encode(b: &Backup) -> String {
    let mut s = String::new();
    s.push_str(MAGIC);
    s.push('\n');
    s.push_str("name ");
    s.push_str(&base64_encode(b.name.as_bytes()));
    s.push('\n');
    for (name, data) in &b.files {
        s.push_str("file ");
        s.push_str(&base64_encode(name.as_bytes()));
        s.push(' ');
        s.push_str(&base64_encode(data));
        s.push('\n');
    }
    s
}

pub fn decode(text: &str) -> Result<Backup, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(MAGIC) {
        return Err("not a Fruitcraft PC backup".into());
    }
    let mut name = String::new();
    let mut files = Vec::new();
    for line in lines {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("name") => {
                let raw = base64_decode(parts.next().unwrap_or("")).ok_or("bad name")?;
                name = String::from_utf8_lossy(&raw).to_string();
            }
            Some("file") => {
                let fname = base64_decode(parts.next().unwrap_or("")).ok_or("bad file name")?;
                let fname = String::from_utf8(fname).map_err(|_| "bad file name")?;
                if !safe_name(&fname) {
                    return Err(format!("unsafe file name in backup: {fname}"));
                }
                let data = base64_decode(parts.next().unwrap_or("")).ok_or("bad file data")?;
                files.push((fname, data));
            }
            _ => {}
        }
    }
    if files.is_empty() {
        return Err("the backup holds no files".into());
    }
    Ok(Backup { name, files })
}

/// Restore key stored in a backup, if any.
pub fn backup_restore_key(b: &Backup) -> Option<String> {
    b.files
        .iter()
        .find(|(n, _)| n == "settings.txt")
        .and_then(|(_, d)| json_string_field(&String::from_utf8_lossy(d), "restoreKey"))
}

/// Writes the backup's files where the game picks them up at its next start.
pub fn stage_import(import_dir: &Path, b: &Backup) -> io::Result<()> {
    fs::create_dir_all(import_dir)?;
    for (name, data) in &b.files {
        if safe_name(name) {
            fs::write(import_dir.join(name), data)?;
        }
    }
    Ok(())
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        let v = B64.iter().position(|&x| x == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip() {
        for s in ["", "f", "fo", "foo", "foob", "fooba", "foobar", "سلام"] {
            let e = base64_encode(s.as_bytes());
            assert_eq!(base64_decode(&e).unwrap(), s.as_bytes(), "{s}");
        }
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert!(base64_decode("@@").is_none());
    }

    #[test]
    fn json_fields() {
        let j = r#"{"music":true,"restoreKey":"ab\"c\u0041","n": 42,"empty":"","nul":null}"#;
        assert_eq!(
            json_string_field(j, "restoreKey").as_deref(),
            Some("ab\"cA")
        );
        assert_eq!(json_string_field(j, "n").as_deref(), Some("42"));
        assert_eq!(json_string_field(j, "empty"), None);
        assert_eq!(json_string_field(j, "nul"), None);
        assert_eq!(json_string_field(j, "missing"), None);
        assert_eq!(
            json_string_field(r#"{"x":"restoreKey","restoreKey":"k"}"#, "restoreKey").as_deref(),
            Some("k")
        );
    }

    #[test]
    fn backup_cycle() {
        let base = std::env::temp_dir().join(format!("fcacc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let save = base.join("save");
        fs::create_dir_all(save.join("ImageCache")).unwrap();
        fs::write(save.join("settings.txt"), r#"{"restoreKey":"R-123"}"#).unwrap();
        fs::write(save.join(DEVICE_FILE), "dev42\n").unwrap();
        fs::write(save.join("ImageCache/a.png"), "img").unwrap();
        fs::write(save.join("fruitcraft-engine.log"), "log").unwrap();
        let info_file = base.join("game.txt");
        fs::write(
            &info_file,
            format!("profile=2\nfolder={}\ndevice=old\n", save.display()),
        )
        .unwrap();

        let info = read_game_info(&info_file);
        assert_eq!(info.folder.as_deref(), Some(save.as_path()));
        let acc = read_account(&info);
        assert_eq!(acc.restore_key.as_deref(), Some("R-123"));
        assert_eq!(
            acc.device.as_deref(),
            Some("dev42"),
            "device file wins over game.txt"
        );

        let b = collect(&save, "علی").unwrap();
        let names: Vec<&str> = b.files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec![DEVICE_FILE, "settings.txt"]);
        let text = encode(&b);
        let back = decode(&text).unwrap();
        assert_eq!(back, b);
        assert_eq!(backup_restore_key(&back).as_deref(), Some("R-123"));
        let import = base.join("import");
        stage_import(&import, &back).unwrap();
        assert_eq!(
            fs::read_to_string(import.join("settings.txt")).unwrap(),
            r#"{"restoreKey":"R-123"}"#
        );

        assert!(decode("hello").is_err());
        let evil = format!(
            "{MAGIC}\nfile {} {}\n",
            base64_encode(b"../x"),
            base64_encode(b"1")
        );
        assert!(decode(&evil).is_err());
        assert_eq!(read_game_info(&base.join("missing")), GameInfo::default());
        fs::remove_dir_all(&base).unwrap();
    }
}
