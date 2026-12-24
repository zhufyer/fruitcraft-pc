//! The live debug stream the bootstrap writes (`fruitcraft-debug.log`, one
//! event per line: `HH:MM:SS.mmm|KIND|text`) and what the debug console
//! does with it: follow the file, format and filter lines. Portable and
//! unit-tested; the window itself is `win/console.rs`.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const FILE: &str = "fruitcraft-debug.log";
/// Lines kept in memory by the console.
pub const MAX_LINES: usize = 20_000;

/// One event, formatted for display: `time  KIND   text`.
pub fn format_line(raw: &str) -> String {
    let mut parts = raw.splitn(3, '|');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(t), Some(k), Some(text)) if k.len() <= 6 && !k.is_empty() => {
            format!("{t}  {k:<6} {text}")
        }
        _ => raw.to_string(),
    }
}

/// Case-insensitive filter; several words must all match; a leading `-`
/// excludes (`net -png`).
pub fn matches(line: &str, filter: &str) -> bool {
    let l = line.to_lowercase();
    filter.split_whitespace().all(|w| {
        let w = w.to_lowercase();
        match w.strip_prefix('-') {
            Some(not) if !not.is_empty() => !l.contains(not),
            _ => l.contains(&w),
        }
    })
}

/// Follows a growing file; starts over when it was truncated or replaced.
pub struct Tail {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

impl Tail {
    /// Starts at the end of what is already there when `from_end`.
    pub fn new(path: &Path, from_end: bool) -> Tail {
        let offset = if from_end {
            std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        Tail {
            path: path.to_path_buf(),
            offset,
            partial: Vec::new(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// New complete lines since the last call (at most 4 MB per call).
    pub fn poll(&mut self) -> Vec<String> {
        let Ok(mut f) = File::open(&self.path) else {
            return Vec::new();
        };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            // truncated (a new session with log_to_file = 0) or rotated
            self.offset = 0;
            self.partial.clear();
        }
        if len == self.offset || f.seek(SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let mut buf = Vec::new();
        let n = f.take(4 * 1024 * 1024).read_to_end(&mut buf).unwrap_or(0);
        self.offset += n as u64;
        self.partial.extend_from_slice(&buf[..n]);
        let mut out = Vec::new();
        while let Some(pos) = self.partial.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=pos).collect();
            let text = String::from_utf8_lossy(&line);
            let text = text.trim_end_matches(['\r', '\n']);
            if !text.is_empty() {
                out.push(text.to_string());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn formats_and_filters() {
        let l = format_line("12:00:01.250|NET<|#3 https://x/player/load status=200");
        assert_eq!(
            l,
            "12:00:01.250  NET<   #3 https://x/player/load status=200"
        );
        assert_eq!(format_line("plain"), "plain");
        assert!(matches(&l, "net< LOAD"));
        assert!(!matches(&l, "net -load"));
        assert!(matches(&l, ""));
    }

    #[test]
    fn follows_appends_and_truncation() {
        let p = std::env::temp_dir().join(format!("fc-tail-{}.log", std::process::id()));
        std::fs::write(&p, "old|INFO|before\n").unwrap();
        let mut t = Tail::new(&p, true);
        assert!(t.poll().is_empty());
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"a|NET>|one\nb|NET<|tw").unwrap();
        assert_eq!(t.poll(), vec!["a|NET>|one".to_string()]);
        f.write_all(b"o\n").unwrap();
        assert_eq!(t.poll(), vec!["b|NET<|two".to_string()]);
        drop(f);
        std::fs::write(&p, "c|SCENE|x\n").unwrap();
        assert_eq!(t.poll(), vec!["c|SCENE|x".to_string()]);
        std::fs::remove_file(&p).unwrap();
        assert!(t.poll().is_empty());
    }
}
