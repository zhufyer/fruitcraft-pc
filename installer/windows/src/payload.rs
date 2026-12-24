//! The game package carried by the setup program.
//!
//! `fruitcraft-setup.exe` = the setup program, then the portable zip
//! (`fruitcraft-vX.Y.Z-windows.zip`, unchanged), then a 16-byte footer:
//! the zip's length (u64, little endian) and the magic `FCSETUP\0`.
//! `scripts/make-setup.py` appends them; the uninstaller is the setup program
//! without them.
//!
//! The zip is read here directly (central directory, stored or deflated
//! entries), so no other copy of the package is needed.
use flate2::read::DeflateDecoder;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

pub const MAGIC: &[u8; 8] = b"FCSETUP\0";
pub const FOOTER: u64 = 16;

/// Where the zip sits inside a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub offset: u64,
    pub len: u64,
}

/// Finds the appended package. `None` for the bare program (uninstaller).
pub fn find(file: &mut File) -> io::Result<Option<Span>> {
    let total = file.seek(SeekFrom::End(0))?;
    if total < FOOTER {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(total - FOOTER))?;
    let mut foot = [0u8; 16];
    file.read_exact(&mut foot)?;
    if &foot[8..] != MAGIC {
        return Ok(None);
    }
    let len = u64::from_le_bytes(foot[..8].try_into().unwrap_or([0; 8]));
    if len == 0 || len > total - FOOTER {
        return Ok(None);
    }
    Ok(Some(Span {
        offset: total - FOOTER - len,
        len,
    }))
}

/// One file of the package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Path inside the install folder ("Fruitcraft/" removed), '/' separated.
    pub path: String,
    pub method: u16,
    pub compressed: u64,
    pub size: u64,
    pub local_header: u64,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

/// A relative path that stays inside the install folder.
pub fn safe_relative(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Lists the files of the zip at `span` (directories left out).
pub fn entries(file: &mut File, span: Span) -> io::Result<Vec<Entry>> {
    // end of central directory: last 22..(22 + 65535) bytes
    let tail_len = span.len.min(22 + 65535);
    file.seek(SeekFrom::Start(span.offset + span.len - tail_len))?;
    let mut tail = vec![0u8; tail_len as usize];
    file.read_exact(&mut tail)?;
    let eocd = (0..=tail.len().saturating_sub(22))
        .rev()
        .find(|&i| u32_at(&tail, i) == 0x0605_4b50)
        .ok_or_else(|| bad("zip end record not found"))?;
    let count = u16_at(&tail, eocd + 10) as usize;
    let cd_size = u32_at(&tail, eocd + 12) as u64;
    let cd_offset = u32_at(&tail, eocd + 16) as u64;
    if cd_offset + cd_size > span.len {
        return Err(bad("zip directory outside the package"));
    }
    file.seek(SeekFrom::Start(span.offset + cd_offset))?;
    let mut cd = vec![0u8; cd_size as usize];
    file.read_exact(&mut cd)?;
    let mut out = Vec::with_capacity(count);
    let mut i = 0usize;
    while i + 46 <= cd.len() && u32_at(&cd, i) == 0x0201_4b50 {
        let flags = u16_at(&cd, i + 8);
        let method = u16_at(&cd, i + 10);
        let compressed = u32_at(&cd, i + 20) as u64;
        let size = u32_at(&cd, i + 24) as u64;
        let name_len = u16_at(&cd, i + 28) as usize;
        let extra_len = u16_at(&cd, i + 30) as usize;
        let comment_len = u16_at(&cd, i + 32) as usize;
        let local_header = u32_at(&cd, i + 42) as u64;
        let name_end = i + 46 + name_len;
        if name_end > cd.len() {
            return Err(bad("zip directory cut short"));
        }
        let raw = &cd[i + 46..name_end];
        let name = if flags & 0x0800 != 0 {
            String::from_utf8_lossy(raw).to_string()
        } else {
            raw.iter().map(|&b| b as char).collect()
        };
        i = name_end + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        let inner = name
            .strip_prefix("Fruitcraft/")
            .unwrap_or(&name)
            .to_string();
        if safe_relative(&inner).is_none() {
            return Err(bad(&format!("unsafe path in package: {name}")));
        }
        if method != 0 && method != 8 {
            return Err(bad(&format!("unsupported compression {method} for {name}")));
        }
        out.push(Entry {
            path: inner,
            method,
            compressed,
            size,
            local_header,
        });
    }
    if out.is_empty() {
        return Err(bad("the package is empty"));
    }
    Ok(out)
}

/// Writes one entry to `dest` (parent folders are created).
pub fn extract(file: &mut File, span: Span, e: &Entry, dest: &Path) -> io::Result<()> {
    file.seek(SeekFrom::Start(span.offset + e.local_header))?;
    let mut head = [0u8; 30];
    file.read_exact(&mut head)?;
    if u32_at(&head, 0) != 0x0403_4b50 {
        return Err(bad("bad zip entry header"));
    }
    let skip = u16_at(&head, 26) as i64 + u16_at(&head, 28) as i64;
    file.seek(SeekFrom::Current(skip))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("fcsetup-part");
    let mut out = File::create(&tmp)?;
    let limited = (&mut *file).take(e.compressed);
    let written = if e.method == 8 {
        io::copy(&mut DeflateDecoder::new(limited), &mut out)?
    } else {
        io::copy(&mut { limited }, &mut out)?
    };
    drop(out);
    if written != e.size {
        let _ = fs::remove_file(&tmp);
        return Err(bad(&format!("{}: size {} != {}", e.path, written, e.size)));
    }
    if dest.exists() && fs::remove_file(dest).is_err() {
        // a program that is still mapped (a launcher that is just closing)
        // cannot be deleted, but it can be renamed out of the way
        let old = dest.with_extension(OLD_EXT);
        let _ = fs::remove_file(&old);
        if let Err(e) = fs::rename(dest, &old) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    }
    let r = fs::rename(&tmp, dest);
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

/// Extension of a replaced file that could not be deleted yet.
pub const OLD_EXT: &str = "fcsetup-old";

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;

    /// Minimal zip writer for the tests (deflate + stored).
    fn zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for (name, data, deflate) in files {
            let body = if *deflate {
                let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
                e.write_all(data).unwrap();
                e.finish().unwrap()
            } else {
                data.to_vec()
            };
            let method: u16 = if *deflate { 8 } else { 0 };
            let off = out.len() as u32;
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend([20, 0, 0, 0]);
            out.extend(method.to_le_bytes());
            out.extend([0u8; 8]); // time, date, crc
            out.extend((body.len() as u32).to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(0u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(&body);
            cd.extend(0x0201_4b50u32.to_le_bytes());
            cd.extend([20, 0, 20, 0, 0, 0]);
            cd.extend(method.to_le_bytes());
            cd.extend([0u8; 8]);
            cd.extend((body.len() as u32).to_le_bytes());
            cd.extend((data.len() as u32).to_le_bytes());
            cd.extend((name.len() as u16).to_le_bytes());
            cd.extend([0u8; 12]); // extra, comment, disk, int attr, ext attr(4)
            cd.extend(off.to_le_bytes());
            cd.extend(name.as_bytes());
        }
        let cd_off = out.len() as u32;
        out.extend(&cd);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((cd.len() as u32).to_le_bytes());
        out.extend(cd_off.to_le_bytes());
        out.extend([0u8; 2]);
        out
    }

    #[test]
    fn appended_package_roundtrip() {
        let base = std::env::temp_dir().join(format!("fcsetup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let big = vec![7u8; 100_000];
        let z = zip(&[
            ("Fruitcraft/", b"", false),
            ("Fruitcraft/Fruitcraft.exe", b"MZ launcher", false),
            ("Fruitcraft/data/main.lua", b"print('hi')", true),
            ("Fruitcraft/engine/big.bin", &big, true),
        ]);
        let setup = base.join("setup.exe");
        let mut bytes = b"MZ program bytes".to_vec();
        bytes.extend(&z);
        bytes.extend((z.len() as u64).to_le_bytes());
        bytes.extend(MAGIC);
        fs::write(&setup, &bytes).unwrap();

        let mut f = File::open(&setup).unwrap();
        let span = find(&mut f).unwrap().unwrap();
        assert_eq!(span.offset, 16);
        let list = entries(&mut f, span).unwrap();
        let names: Vec<&str> = list.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            names,
            vec!["Fruitcraft.exe", "data/main.lua", "engine/big.bin"]
        );
        let dest = base.join("out");
        for e in &list {
            extract(&mut f, span, e, &dest.join(safe_relative(&e.path).unwrap())).unwrap();
        }
        assert_eq!(
            fs::read(dest.join("data/main.lua")).unwrap(),
            b"print('hi')"
        );
        assert_eq!(fs::read(dest.join("engine/big.bin")).unwrap(), big);
        assert_eq!(
            fs::read(dest.join("Fruitcraft.exe")).unwrap(),
            b"MZ launcher"
        );

        fs::write(base.join("bare.exe"), b"MZ only the program").unwrap();
        assert_eq!(
            find(&mut File::open(base.join("bare.exe")).unwrap()).unwrap(),
            None
        );
        fs::remove_dir_all(&base).unwrap();
    }

    /// `FC_SETUP_FILE=path/to/fruitcraft-vX-setup.exe cargo test` checks a
    /// real setup program built by scripts/make-setup.py (CI does this).
    #[test]
    fn real_setup_if_given() {
        let Some(path) = std::env::var_os("FC_SETUP_FILE") else {
            return;
        };
        let mut f = File::open(path).unwrap();
        let span = find(&mut f).unwrap().expect("setup carries a package");
        let list = entries(&mut f, span).unwrap();
        assert!(list.iter().any(|e| e.path == "Fruitcraft.exe"));
        assert!(list.iter().any(|e| e.path == "data/main.lu"));
        let dir = std::env::temp_dir().join(format!("fcreal-{}", std::process::id()));
        let main = list.iter().find(|e| e.path == "data/main.lua").unwrap();
        extract(&mut f, span, main, &dir.join("main.lua")).unwrap();
        assert!(fs::read_to_string(dir.join("main.lua"))
            .unwrap()
            .contains("Fruitcraft PC"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unsafe_paths() {
        assert!(safe_relative("../x").is_none());
        assert!(safe_relative("/etc/x").is_none());
        assert!(safe_relative("a/../../x").is_none());
        assert_eq!(safe_relative("a/./b").unwrap(), PathBuf::from("a/b"));
    }
}
