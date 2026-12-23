//! Launcher state on disk, compatible with 0.1.x:
//!
//! ```text
//! %APPDATA%\Fruitcraft\lastprofile.txt        "1".."4"
//! %APPDATA%\Fruitcraft\server.txt             "mycountry" | "auto" | "global"
//! %APPDATA%\Fruitcraft\graphics.txt           "auto" | "software"   (0.2.1+)
//! %APPDATA%\Fruitcraft\profiles\pN\profile.txt  profile name (file = created)
//! ```
use crate::graphics::GraphicsChoice;
use crate::server::ServerChoice;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const PROFILE_COUNT: usize = 4;
/// Longest profile name accepted (characters).
pub const MAX_NAME_CHARS: usize = 32;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// `None` = the slot was never created.
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Settings {
    dir: PathBuf,
    /// Selected profile, 1..=4.
    pub selected: usize,
    pub server: ServerChoice,
    pub graphics: GraphicsChoice,
    pub profiles: [Profile; PROFILE_COUNT],
}

impl Settings {
    /// Reads everything below `dir`; missing or broken files fall back to
    /// defaults instead of failing.
    pub fn load(dir: &Path) -> Settings {
        let selected = read_trimmed(&dir.join("lastprofile.txt"))
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| (1..=PROFILE_COUNT).contains(n))
            .unwrap_or(1);
        let server = read_trimmed(&dir.join("server.txt"))
            .and_then(|s| ServerChoice::parse(&s))
            .unwrap_or(ServerChoice::Auto);
        let graphics = read_trimmed(&dir.join("graphics.txt"))
            .and_then(|s| GraphicsChoice::parse(&s))
            .unwrap_or(GraphicsChoice::Auto);
        let mut profiles: [Profile; PROFILE_COUNT] = Default::default();
        for (i, p) in profiles.iter_mut().enumerate() {
            let file = profile_file(dir, i + 1);
            if file.is_file() {
                let name = read_trimmed(&file)
                    .map(|s| clean_name(&s))
                    .unwrap_or_default();
                p.name = Some(name);
            }
        }
        Settings {
            dir: dir.to_path_buf(),
            selected,
            server,
            graphics,
            profiles,
        }
    }

    #[allow(dead_code)] // used by tests and diagnostics
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Name to show for a profile slot (1-based).
    pub fn display_name(&self, n: usize) -> Option<&str> {
        self.profiles[n - 1]
            .name
            .as_deref()
            .filter(|s| !s.is_empty())
    }

    pub fn is_created(&self, n: usize) -> bool {
        self.profiles[n - 1].name.is_some()
    }

    /// First slot that was never created.
    pub fn first_free(&self) -> Option<usize> {
        (1..=PROFILE_COUNT).find(|&n| !self.is_created(n))
    }

    /// Creates or renames profile `n` and writes it to disk.
    pub fn save_profile(&mut self, n: usize, name: &str) -> io::Result<()> {
        let name = clean_name(name);
        let file = profile_file(&self.dir, n);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&file, name.as_bytes())?;
        self.profiles[n - 1].name = Some(name);
        Ok(())
    }

    pub fn save_selected(&mut self, n: usize) -> io::Result<()> {
        assert!((1..=PROFILE_COUNT).contains(&n));
        self.selected = n;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("lastprofile.txt"), n.to_string())
    }

    pub fn save_graphics(&mut self, choice: GraphicsChoice) -> io::Result<()> {
        self.graphics = choice;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("graphics.txt"), choice.as_str())
    }

    pub fn save_server(&mut self, choice: ServerChoice) -> io::Result<()> {
        self.server = choice;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("server.txt"), choice.as_str())
    }
}

fn profile_file(dir: &Path, n: usize) -> PathBuf {
    dir.join("profiles")
        .join(format!("p{n}"))
        .join("profile.txt")
}

fn read_trimmed(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(text.trim_start_matches('\u{feff}').trim().to_string())
}

/// One line, no control characters, at most `MAX_NAME_CHARS` characters.
pub fn clean_name(s: &str) -> String {
    let one_line: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    one_line
        .trim()
        .chars()
        .take(MAX_NAME_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fcset-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn defaults_when_empty() {
        let d = tmp("empty");
        let s = Settings::load(&d);
        assert_eq!(s.selected, 1);
        assert_eq!(s.server, ServerChoice::Auto);
        assert_eq!(s.first_free(), Some(1));
        assert!(!d.exists(), "loading must not create anything");
    }

    #[test]
    fn roundtrip_and_legacy_files() {
        let d = tmp("rt");
        fs::create_dir_all(d.join("profiles/p2")).unwrap();
        fs::write(d.join("lastprofile.txt"), "3\r\n").unwrap();
        fs::write(d.join("server.txt"), "2").unwrap(); // 0.1.13 digit format
        fs::write(d.join("profiles/p2/profile.txt"), "\u{feff}علی\n").unwrap();
        let mut s = Settings::load(&d);
        assert_eq!(s.selected, 3);
        assert_eq!(s.server, ServerChoice::Global);
        assert_eq!(s.display_name(2), Some("علی"));
        assert!(s.is_created(2) && !s.is_created(1));
        assert_eq!(s.first_free(), Some(1));

        s.save_profile(4, "  سارا\n\tتست ").unwrap();
        s.save_selected(4).unwrap();
        s.save_server(ServerChoice::Iran).unwrap();
        let again = Settings::load(&d);
        assert_eq!(again.display_name(4), Some("سارا  تست"));
        assert_eq!(again.selected, 4);
        assert_eq!(again.server, ServerChoice::Iran);
        assert_eq!(
            fs::read_to_string(d.join("server.txt")).unwrap(),
            "mycountry"
        );
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn bad_values_fall_back() {
        let d = tmp("bad");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("lastprofile.txt"), "9").unwrap();
        fs::write(d.join("server.txt"), "??").unwrap();
        let s = Settings::load(&d);
        assert_eq!(s.selected, 1);
        assert_eq!(s.server, ServerChoice::Auto);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn name_cleaning() {
        assert_eq!(clean_name("a\nb"), "a b");
        assert_eq!(clean_name(&"x".repeat(50)).chars().count(), MAX_NAME_CHARS);
        assert_eq!(clean_name("   "), "");
    }
}
