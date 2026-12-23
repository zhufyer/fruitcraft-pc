//! Append-only launcher log (`fruitcraft.log`), rotated at 1 MiB.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 1024 * 1024;

static LOG_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Selects the log file. Rotates an oversized previous log to `*.old`.
pub fn init(path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        if meta.len() > MAX_LOG_BYTES {
            let old = path.with_extension("log.old");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(path, &old);
        }
    }
    if let Ok(mut slot) = LOG_FILE.lock() {
        *slot = Some(path.to_path_buf());
    }
}

/// Current log file, if `init` was called.
pub fn path() -> Option<PathBuf> {
    LOG_FILE.lock().ok().and_then(|p| p.clone())
}

/// Writes one line. Logging never fails the caller.
pub fn write(msg: &str) {
    let Some(path) = path() else { return };
    let line = format!("{} {}\n", timestamp_utc(SystemTime::now()), msg);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// `2026-12-23 12:00:05Z` without any date library.
pub fn timestamp_utc(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

/// Days since 1970-01-01 -> (year, month, day). Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[macro_export]
macro_rules! logf {
    ($($arg:tt)*) => { $crate::log::write(&format!($($arg)*)) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn timestamps() {
        assert_eq!(timestamp_utc(UNIX_EPOCH), "1970-01-01 00:00:00Z");
        let t = UNIX_EPOCH + Duration::from_secs(1_798_027_205);
        assert_eq!(timestamp_utc(t), "2026-12-23 12:00:05Z");
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400); // 2000-02-29
        assert_eq!(timestamp_utc(leap), "2000-02-29 00:00:00Z");
    }

    #[test]
    fn writes_and_rotates() {
        let dir = std::env::temp_dir().join(format!("fclog-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("fruitcraft.log");
        fs::write(&p, vec![b'x'; (MAX_LOG_BYTES + 10) as usize]).unwrap();
        init(&p);
        write("hello");
        let text = fs::read_to_string(&p).unwrap();
        assert!(text.ends_with("hello\n"));
        assert!(dir.join("fruitcraft.log.old").is_file());
        fs::remove_dir_all(&dir).unwrap();
    }
}
