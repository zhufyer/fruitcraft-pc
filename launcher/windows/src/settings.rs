//! Launcher state on disk, compatible with 0.1.x / 0.2.x:
//!
//! ```text
//! %APPDATA%\Fruitcraft\lastprofile.txt          selected profile id
//! %APPDATA%\Fruitcraft\server.txt               "mycountry" | "auto" | "global"
//! %APPDATA%\Fruitcraft\graphics.txt             "auto" | "software"   (0.2.1+)
//! %APPDATA%\Fruitcraft\window.txt               "fullscreen" | "windowed" [scale %] (0.2.2+)
//! %APPDATA%\Fruitcraft\update.txt               "auto" | "off": check for updates at start (0.2.2+)
//! %APPDATA%\Fruitcraft\profiles\pN\profile.txt  profile N's name (file = profile exists)
//! %APPDATA%\Fruitcraft\profiles\pN\profile.deleted.txt
//!                                               a removed profile (its game data is kept)
//! %APPDATA%\Fruitcraft\profiles\pN\game.txt     written by the game: save folder, device id
//! %APPDATA%\Fruitcraft\profiles\pN\import\      backup files the game moves in at its next start
//! ```
//! Profile ids are never reused, so a new profile is always a new game account
//! (the game keeps profile N's save in `Documents\fruitcraft-profile-N`).
use crate::graphics::GraphicsChoice;
use crate::server::ServerChoice;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Most profiles the launcher shows at once.
/// No limit on the number of profiles (0.2.2: the sidebar scrolls). This is
/// only a sanity bound against a runaway loop, far above any real use.
pub const MAX_PROFILES: usize = 10_000;
/// Longest profile name accepted (characters).
pub const MAX_NAME_CHARS: usize = 32;

/// How the game window is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    /// Borderless, covering the whole screen.
    Fullscreen,
    /// Borderless 16:9 window, `scale` percent of the work area.
    Windowed,
}

impl WindowMode {
    pub fn as_str(self) -> &'static str {
        match self {
            WindowMode::Fullscreen => "fullscreen",
            WindowMode::Windowed => "windowed",
        }
    }
    pub fn parse(s: &str) -> Option<WindowMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fullscreen" | "full" => Some(WindowMode::Fullscreen),
            "windowed" | "window" => Some(WindowMode::Windowed),
            _ => None,
        }
    }
}

/// Window sizes offered for the windowed mode (percent of the work area).
pub const WINDOW_SCALES: [u32; 3] = [70, 85, 100];
pub const DEFAULT_SCALE: u32 = 85;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: usize,
    /// May be empty (0.1.x created unnamed profiles).
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Settings {
    dir: PathBuf,
    /// Selected profile id.
    pub selected: usize,
    pub server: ServerChoice,
    pub graphics: GraphicsChoice,
    pub window: WindowMode,
    pub window_scale: u32,
    /// Check the release manifest for a newer version at every start.
    pub auto_update: bool,
    /// Existing profiles, ordered by id.
    pub profiles: Vec<Profile>,
}

impl Settings {
    /// Reads everything below `dir`; missing or broken files fall back to
    /// defaults instead of failing. Never writes.
    pub fn load(dir: &Path) -> Settings {
        let server = read_trimmed(&dir.join("server.txt"))
            .and_then(|s| ServerChoice::parse(&s))
            .unwrap_or(ServerChoice::Auto);
        let graphics = read_trimmed(&dir.join("graphics.txt"))
            .and_then(|s| GraphicsChoice::parse(&s))
            .unwrap_or(GraphicsChoice::Auto);
        let (window, window_scale) = read_trimmed(&dir.join("window.txt"))
            .map(|s| {
                let mut parts = s.split_whitespace();
                let mode = parts
                    .next()
                    .and_then(WindowMode::parse)
                    .unwrap_or(WindowMode::Fullscreen);
                let scale = parts
                    .next()
                    .and_then(|p| p.parse::<u32>().ok())
                    .filter(|p| WINDOW_SCALES.contains(p))
                    .unwrap_or(DEFAULT_SCALE);
                (mode, scale)
            })
            .unwrap_or((WindowMode::Fullscreen, DEFAULT_SCALE));
        let auto_update = read_trimmed(&dir.join("update.txt"))
            .map(|s| {
                !matches!(
                    s.to_ascii_lowercase().as_str(),
                    "off" | "0" | "no" | "false"
                )
            })
            .unwrap_or(true);
        let mut profiles = Vec::new();
        for id in profile_ids(dir) {
            let file = profile_file(dir, id);
            if file.is_file() {
                let name = read_trimmed(&file)
                    .map(|s| clean_name(&s))
                    .unwrap_or_default();
                profiles.push(Profile { id, name });
            }
        }
        profiles.sort_by_key(|p| p.id);
        let wanted =
            read_trimmed(&dir.join("lastprofile.txt")).and_then(|s| s.parse::<usize>().ok());
        let selected = wanted
            .filter(|id| profiles.iter().any(|p| p.id == *id))
            .or_else(|| profiles.first().map(|p| p.id))
            .unwrap_or(1);
        Settings {
            dir: dir.to_path_buf(),
            selected,
            server,
            graphics,
            window,
            window_scale,
            auto_update,
            profiles,
        }
    }

    #[allow(dead_code)] // tests and diagnostics
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn profile(&self, id: usize) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn exists(&self, id: usize) -> bool {
        self.profile(id).is_some()
    }

    /// Position of a profile in the list.
    pub fn index_of(&self, id: usize) -> Option<usize> {
        self.profiles.iter().position(|p| p.id == id)
    }

    pub fn can_create(&self) -> bool {
        self.profiles.len() < MAX_PROFILES
    }

    /// Next id never used before (deleted profiles keep theirs).
    pub fn next_id(&self) -> usize {
        let on_disk = profile_ids(&self.dir).into_iter().max().unwrap_or(0);
        let loaded = self.profiles.iter().map(|p| p.id).max().unwrap_or(0);
        on_disk.max(loaded) + 1
    }

    /// Creates profile 1 when there is none yet (first start).
    pub fn ensure_one(&mut self, default_name: &str) -> io::Result<()> {
        if self.profiles.is_empty() {
            let id = self.create_profile(default_name)?;
            self.save_selected(id)?;
        }
        Ok(())
    }

    /// Creates a new profile (= a new game account) and returns its id.
    pub fn create_profile(&mut self, name: &str) -> io::Result<usize> {
        if !self.can_create() {
            return Err(io::Error::other("too many profiles"));
        }
        let id = self.next_id();
        self.write_profile(id, name)?;
        Ok(id)
    }

    pub fn rename_profile(&mut self, id: usize, name: &str) -> io::Result<()> {
        if !self.exists(id) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no such profile"));
        }
        self.write_profile(id, name)
    }

    fn write_profile(&mut self, id: usize, name: &str) -> io::Result<()> {
        let name = clean_name(name);
        let file = profile_file(&self.dir, id);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&file, name.as_bytes())?;
        match self.profiles.iter_mut().find(|p| p.id == id) {
            Some(p) => p.name = name,
            None => {
                self.profiles.push(Profile { id, name });
                self.profiles.sort_by_key(|p| p.id);
            }
        }
        Ok(())
    }

    /// Removes a profile from the launcher. Its game data stays on disk (the
    /// id is never reused), so a backup or the recovery code can bring the
    /// account back. The last profile cannot be removed.
    pub fn delete_profile(&mut self, id: usize) -> io::Result<()> {
        if self.profiles.len() <= 1 {
            return Err(io::Error::other("the last profile cannot be removed"));
        }
        let file = profile_file(&self.dir, id);
        fs::rename(&file, file.with_file_name("profile.deleted.txt"))?;
        self.profiles.retain(|p| p.id != id);
        if self.selected == id {
            let first = self.profiles[0].id;
            self.save_selected(first)?;
        }
        Ok(())
    }

    pub fn save_selected(&mut self, id: usize) -> io::Result<()> {
        self.selected = id;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("lastprofile.txt"), id.to_string())
    }

    pub fn save_graphics(&mut self, choice: GraphicsChoice) -> io::Result<()> {
        self.graphics = choice;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("graphics.txt"), choice.as_str())
    }

    pub fn save_auto_update(&mut self, on: bool) -> io::Result<()> {
        self.auto_update = on;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("update.txt"), if on { "auto" } else { "off" })
    }

    pub fn save_server(&mut self, choice: ServerChoice) -> io::Result<()> {
        self.server = choice;
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("server.txt"), choice.as_str())
    }

    pub fn save_window(&mut self, mode: WindowMode, scale: u32) -> io::Result<()> {
        self.window = mode;
        if WINDOW_SCALES.contains(&scale) {
            self.window_scale = scale;
        }
        fs::create_dir_all(&self.dir)?;
        fs::write(
            self.dir.join("window.txt"),
            format!("{} {}", mode.as_str(), self.window_scale),
        )
    }

    /// `profiles\pN` (launcher-side files of profile N).
    pub fn profile_dir(&self, id: usize) -> PathBuf {
        self.dir.join("profiles").join(format!("p{id}"))
    }

    /// File the game writes for the launcher (save folder, device id).
    pub fn game_info_file(&self, id: usize) -> PathBuf {
        self.profile_dir(id).join("game.txt")
    }

    /// Folder with restored backup files the game moves in at its next start.
    pub fn import_dir(&self, id: usize) -> PathBuf {
        self.profile_dir(id).join("import")
    }
}

fn profile_file(dir: &Path, id: usize) -> PathBuf {
    dir.join("profiles")
        .join(format!("p{id}"))
        .join("profile.txt")
}

/// Every `profiles\pN` folder id on disk (existing or deleted profiles).
fn profile_ids(dir: &Path) -> Vec<usize> {
    let Ok(rd) = fs::read_dir(dir.join("profiles")) else {
        return Vec::new();
    };
    rd.flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.strip_prefix('p')?.parse::<usize>().ok()
        })
        .filter(|&id| id >= 1)
        .collect()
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
        assert_eq!(s.window, WindowMode::Fullscreen);
        assert_eq!(s.window_scale, DEFAULT_SCALE);
        assert!(s.profiles.is_empty());
        assert!(s.auto_update, "update checks are on by default");
        assert_eq!(s.next_id(), 1);
        assert!(!d.exists(), "loading must not create anything");
    }

    #[test]
    fn auto_update_switch() {
        let d = tmp("upd");
        let mut s = Settings::load(&d);
        s.save_auto_update(false).unwrap();
        assert!(!Settings::load(&d).auto_update);
        s.save_auto_update(true).unwrap();
        assert!(Settings::load(&d).auto_update);
        fs::write(d.join("update.txt"), "OFF\r\n").unwrap();
        assert!(!Settings::load(&d).auto_update);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn roundtrip_and_legacy_files() {
        let d = tmp("rt");
        fs::create_dir_all(d.join("profiles/p2")).unwrap();
        fs::create_dir_all(d.join("profiles/p3")).unwrap();
        fs::write(d.join("lastprofile.txt"), "3\r\n").unwrap();
        fs::write(d.join("server.txt"), "2").unwrap(); // 0.1.13 digit format
        fs::write(d.join("profiles/p2/profile.txt"), "\u{feff}علی\n").unwrap();
        fs::write(d.join("profiles/p3/profile.txt"), "").unwrap();
        let mut s = Settings::load(&d);
        assert_eq!(s.selected, 3);
        assert_eq!(s.server, ServerChoice::Global);
        assert_eq!(s.profile(2).unwrap().name, "علی");
        assert_eq!(s.profile(3).unwrap().name, "");
        assert!(!s.exists(1));

        let id = s.create_profile("  سارا\n\tتست ").unwrap();
        assert_eq!(id, 4);
        s.save_selected(id).unwrap();
        s.save_server(ServerChoice::Iran).unwrap();
        s.save_window(WindowMode::Windowed, 70).unwrap();
        let again = Settings::load(&d);
        assert_eq!(again.profile(4).unwrap().name, "سارا  تست");
        assert_eq!(again.selected, 4);
        assert_eq!(again.server, ServerChoice::Iran);
        assert_eq!(
            (again.window, again.window_scale),
            (WindowMode::Windowed, 70)
        );
        assert_eq!(
            fs::read_to_string(d.join("server.txt")).unwrap(),
            "mycountry"
        );
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn delete_keeps_ids_unique() {
        let d = tmp("del");
        let mut s = Settings::load(&d);
        s.ensure_one("پروفایل ۱").unwrap();
        assert_eq!(s.profiles.len(), 1);
        assert!(s.delete_profile(1).is_err(), "last profile stays");
        let b = s.create_profile("b").unwrap();
        let c = s.create_profile("c").unwrap();
        assert_eq!((b, c), (2, 3));
        s.save_selected(c).unwrap();
        s.delete_profile(c).unwrap();
        assert_eq!(s.selected, 1, "selection moves to the first profile");
        assert!(d.join("profiles/p3/profile.deleted.txt").is_file());
        let mut again = Settings::load(&d);
        assert_eq!(again.profiles.len(), 2);
        assert_eq!(
            again.create_profile("d").unwrap(),
            4,
            "deleted ids are not reused"
        );
        again.rename_profile(2, "bb").unwrap();
        assert_eq!(Settings::load(&d).profile(2).unwrap().name, "bb");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn limit_and_bad_values() {
        let d = tmp("bad");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("lastprofile.txt"), "9").unwrap();
        fs::write(d.join("server.txt"), "??").unwrap();
        fs::write(d.join("window.txt"), "windowed 33").unwrap();
        let mut s = Settings::load(&d);
        assert_eq!(s.selected, 1);
        assert_eq!(s.server, ServerChoice::Auto);
        assert_eq!(
            (s.window, s.window_scale),
            (WindowMode::Windowed, DEFAULT_SCALE)
        );
        // far more than the 8 of 0.2.1: no limit any more
        for i in 0..25 {
            s.create_profile(&format!("p{i}")).unwrap();
        }
        assert!(s.can_create());
        assert_eq!(s.profiles.len(), 25);
        let reloaded = Settings::load(&d);
        assert_eq!(reloaded.profiles.len(), 25);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn name_cleaning() {
        assert_eq!(clean_name("a\nb"), "a b");
        assert_eq!(clean_name(&"x".repeat(50)).chars().count(), MAX_NAME_CHARS);
        assert_eq!(clean_name("   "), "");
    }
}
