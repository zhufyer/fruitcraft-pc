//! Launcher state on disk, compatible with 0.1.x / 0.2.x:
//!
//! ```text
//! %APPDATA%\Fruitcraft\lastprofile.txt          selected profile id
//! %APPDATA%\Fruitcraft\server.txt               "mycountry" | "auto" | "global"
//! %APPDATA%\Fruitcraft\graphics.txt             "auto" | "software"   (0.2.1+)
//! %APPDATA%\Fruitcraft\window.txt               "<mode> <W>x<H> remember=<0|1> [rect=x,y,w,h]" (0.2.2+;
//!                                               mode "windowed" | "borderless" | "fullscreen")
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
    /// A normal window with title bar and sizing frame (default).
    Windowed,
    /// A window without title bar or frame.
    Borderless,
    /// Borderless, covering the whole screen.
    Fullscreen,
}

impl WindowMode {
    pub const ALL: [WindowMode; 3] = [
        WindowMode::Windowed,
        WindowMode::Borderless,
        WindowMode::Fullscreen,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            WindowMode::Windowed => "windowed",
            WindowMode::Borderless => "borderless",
            WindowMode::Fullscreen => "fullscreen",
        }
    }
    pub fn parse(s: &str) -> Option<WindowMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "windowed" | "window" | "framed" => Some(WindowMode::Windowed),
            "borderless" => Some(WindowMode::Borderless),
            "fullscreen" | "full" => Some(WindowMode::Fullscreen),
            _ => None,
        }
    }
}

/// Game window sizes offered in Settings (client area, 16:9-ish).
pub const RESOLUTIONS: [(u32, u32); 5] = [
    (960, 540),
    (1280, 720),
    (1366, 768),
    (1600, 900),
    (1920, 1080),
];
pub const DEFAULT_SIZE: (u32, u32) = (1280, 720);
/// Bounds for a custom size (the work area clamps it further when placed).
pub const MIN_SIZE: (u32, u32) = (640, 360);
pub const MAX_SIZE: (u32, u32) = (7680, 4320);

/// `"1440x810"`, `"1440×810"`, `"1440 810"`, Persian / Arabic digits.
pub fn parse_size(s: &str) -> Option<(u32, u32)> {
    let ascii: String = s
        .chars()
        .map(|c| match c {
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            'x' | 'X' | '×' | '*' | ',' | '،' => ' ',
            c => c,
        })
        .collect();
    let mut it = ascii.split_whitespace().map(|p| p.parse::<u32>().ok());
    let (w, h) = (it.next()??, it.next()??);
    if it.next().is_some() {
        return None;
    }
    Some(clamp_size((w, h)))
}

pub fn clamp_size((w, h): (u32, u32)) -> (u32, u32) {
    (
        w.clamp(MIN_SIZE.0, MAX_SIZE.0),
        h.clamp(MIN_SIZE.1, MAX_SIZE.1),
    )
}

/// Game window client rectangle (screen coordinates) remembered from the last session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// What deleting a profile did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Deleted {
    /// Files / folders of the game's save removed (wipe chosen).
    pub wiped: Vec<PathBuf>,
    /// The fresh profile created because the last one was deleted.
    pub created: Option<usize>,
}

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
    /// Game window client size (Windowed / Borderless).
    pub window_size: (u32, u32),
    /// Remember the game window's size and position after each session.
    pub remember_window: bool,
    /// The remembered rectangle (cleared when the size is changed in Settings).
    pub window_rect: Option<SavedRect>,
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
        let (window, window_size, remember_window, window_rect) = parse_window(
            read_trimmed(&dir.join("window.txt"))
                .as_deref()
                .unwrap_or(""),
        );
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
            window_size,
            remember_window,
            window_rect,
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

    /// Removes a profile from the launcher (the id is never reused). Its game
    /// save stays on disk unless `wipe_saves`, so a backup or the recovery
    /// code can bring the account back. Deleting the selected profile selects
    /// its neighbour; deleting the last one creates a fresh profile named
    /// `fresh_name`.
    pub fn delete_profile(
        &mut self,
        id: usize,
        wipe_saves: bool,
        fresh_name: &str,
    ) -> io::Result<Deleted> {
        let Some(index) = self.index_of(id) else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no such profile"));
        };
        let mut done = Deleted::default();
        if wipe_saves {
            done.wiped = self.wipe_saves(id)?;
        }
        let file = profile_file(&self.dir, id);
        fs::rename(&file, file.with_file_name("profile.deleted.txt"))?;
        self.profiles.remove(index);
        if self.profiles.is_empty() {
            let fresh = self.create_profile(fresh_name)?;
            done.created = Some(fresh);
            self.save_selected(fresh)?;
        } else if self.selected == id || !self.exists(self.selected) {
            let next = self.profiles[index.min(self.profiles.len() - 1)].id;
            self.save_selected(next)?;
        }
        Ok(done)
    }

    /// Removes the game's save of profile `id`: its own `fruitcraft-profile-N`
    /// folder, or for profile 1 (the plain Documents folder, shared with
    /// everything else there) only the account files the game writes. The
    /// launcher-side `game.txt` and `import\` go too.
    fn wipe_saves(&self, id: usize) -> io::Result<Vec<PathBuf>> {
        let mut gone = Vec::new();
        let info = crate::account::read_game_info(&self.game_info_file(id));
        if let Some(folder) = info.folder.filter(|f| f.is_dir()) {
            let own = folder
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .is_some_and(|n| n == format!("fruitcraft-profile-{id}"));
            if own {
                fs::remove_dir_all(&folder)?;
                gone.push(folder);
            } else if id == 1 {
                // profile 1 lives in the plain save folder: only its account files
                for f in PROFILE1_ACCOUNT_FILES {
                    let p = folder.join(f);
                    if p.is_file() {
                        fs::remove_file(&p)?;
                        gone.push(p);
                    }
                }
            }
        }
        let info_file = self.game_info_file(id);
        if info_file.is_file() {
            fs::remove_file(&info_file)?;
        }
        let import = self.import_dir(id);
        if import.is_dir() {
            fs::remove_dir_all(&import)?;
        }
        Ok(gone)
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

    pub fn save_window(&mut self, mode: WindowMode) -> io::Result<()> {
        self.window = mode;
        self.write_window()
    }

    /// A new game window size (forgets the remembered rectangle).
    pub fn save_size(&mut self, size: (u32, u32)) -> io::Result<()> {
        self.window_size = clamp_size(size);
        self.window_rect = None;
        self.write_window()
    }

    pub fn save_remember(&mut self, on: bool) -> io::Result<()> {
        self.remember_window = on;
        if !on {
            self.window_rect = None;
        }
        self.write_window()
    }

    /// After a session: the window's last rectangle (kept only when remembering).
    pub fn save_rect(&mut self, rect: Option<SavedRect>) -> io::Result<()> {
        if !self.remember_window {
            return Ok(());
        }
        self.window_rect = rect.filter(|r| r.w >= 200 && r.h >= 120);
        self.write_window()
    }

    fn write_window(&self) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut line = format!(
            "{} {}x{} remember={}",
            self.window.as_str(),
            self.window_size.0,
            self.window_size.1,
            u8::from(self.remember_window)
        );
        if let Some(r) = self.window_rect {
            line.push_str(&format!(" rect={},{},{},{}", r.x, r.y, r.w, r.h));
        }
        fs::write(self.dir.join("window.txt"), line)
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

/// Account files the game keeps in profile 1's save folder (plain Documents).
const PROFILE1_ACCOUNT_FILES: [&str; 3] = [
    "settings.txt",
    "fruitcraft-pc-device.txt",
    "profile-snapshot.json",
];

/// `window.txt`. Files of earlier 0.2.x builds (`"fullscreen 85"`: a mode
/// and a percent) fall back to the new default, a 1280 x 720 window.
fn parse_window(text: &str) -> (WindowMode, (u32, u32), bool, Option<SavedRect>) {
    let default = (WindowMode::Windowed, DEFAULT_SIZE, true, None);
    let mut parts = text.split_whitespace();
    let Some(mode) = parts.next().and_then(WindowMode::parse) else {
        return default;
    };
    let Some(size) = parts
        .next()
        .and_then(|p| p.contains(['x', 'X', '×']).then(|| parse_size(p)).flatten())
    else {
        return default;
    };
    let mut remember = true;
    let mut rect = None;
    for p in parts {
        if let Some(v) = p.strip_prefix("remember=") {
            remember = v != "0";
        } else if let Some(v) = p.strip_prefix("rect=") {
            let n: Vec<i32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
            if let [x, y, w, h] = n[..] {
                if w >= 200 && h >= 120 {
                    rect = Some(SavedRect { x, y, w, h });
                }
            }
        }
    }
    (mode, size, remember, rect.filter(|_| remember))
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
        assert_eq!(s.window, WindowMode::Windowed, "windowed by default");
        assert_eq!(s.window_size, (1280, 720));
        assert!(s.remember_window && s.window_rect.is_none());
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
        s.save_window(WindowMode::Borderless).unwrap();
        s.save_size((1600, 900)).unwrap();
        s.save_rect(Some(SavedRect {
            x: 10,
            y: 20,
            w: 1616,
            h: 939,
        }))
        .unwrap();
        let again = Settings::load(&d);
        assert_eq!(again.profile(4).unwrap().name, "سارا  تست");
        assert_eq!(again.selected, 4);
        assert_eq!(again.server, ServerChoice::Iran);
        assert_eq!(
            (again.window, again.window_size, again.remember_window),
            (WindowMode::Borderless, (1600, 900), true)
        );
        assert_eq!(
            again.window_rect,
            Some(SavedRect {
                x: 10,
                y: 20,
                w: 1616,
                h: 939
            })
        );
        let mut again = again;
        again.save_size((1280, 720)).unwrap();
        assert!(
            Settings::load(&d).window_rect.is_none(),
            "a new size forgets the rect"
        );
        again.save_remember(false).unwrap();
        again
            .save_rect(Some(SavedRect {
                x: 1,
                y: 1,
                w: 900,
                h: 500,
            }))
            .unwrap();
        let l = Settings::load(&d);
        assert!(!l.remember_window && l.window_rect.is_none());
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
        let b = s.create_profile("b").unwrap();
        let c = s.create_profile("c").unwrap();
        assert_eq!((b, c), (2, 3));
        s.save_selected(b).unwrap();
        let r = s.delete_profile(b, false, "x").unwrap();
        assert_eq!(r, Deleted::default());
        assert_eq!(s.selected, 3, "selection moves to the neighbour below");
        s.delete_profile(3, false, "x").unwrap();
        assert_eq!(s.selected, 1, "... or above for the last row");
        assert!(d.join("profiles/p3/profile.deleted.txt").is_file());
        // the last profile: a fresh one takes its place
        let r = s.delete_profile(1, false, "پروفایل ۱").unwrap();
        assert_eq!(r.created, Some(4), "deleted ids are not reused");
        assert_eq!(s.selected, 4);
        assert_eq!(s.profile(4).unwrap().name, "پروفایل ۱");
        let mut again = Settings::load(&d);
        assert_eq!(again.profiles.len(), 1);
        assert_eq!(again.selected, 4);
        again.rename_profile(4, "bb").unwrap();
        assert_eq!(Settings::load(&d).profile(4).unwrap().name, "bb");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn limit_and_bad_values() {
        let d = tmp("bad");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("lastprofile.txt"), "9").unwrap();
        fs::write(d.join("server.txt"), "??").unwrap();
        fs::write(d.join("window.txt"), "fullscreen 85").unwrap(); // 0.2.2 beta format
        let mut s = Settings::load(&d);
        assert_eq!(s.selected, 1);
        assert_eq!(s.server, ServerChoice::Auto);
        assert_eq!(
            (s.window, s.window_size),
            (WindowMode::Windowed, DEFAULT_SIZE),
            "old files fall back to the 1280 x 720 window"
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
    fn wipe_saves() {
        let d = tmp("wipe");
        let docs = tmp("wipedocs");
        let mut s = Settings::load(&d);
        s.ensure_one("a").unwrap();
        let two = s.create_profile("b").unwrap();
        let f2 = docs.join("fruitcraft-profile-2");
        fs::create_dir_all(f2.join("ImageCache")).unwrap();
        fs::write(f2.join("settings.txt"), "{}").unwrap();
        fs::write(
            s.game_info_file(two),
            format!("profile=2\nfolder={}\ndevice=x\n", f2.display()),
        )
        .unwrap();
        fs::write(docs.join("settings.txt"), "{}").unwrap();
        fs::write(docs.join("other.doc"), "keep").unwrap();
        fs::write(
            s.game_info_file(1),
            format!("profile=1\nfolder={}\ndevice=y\n", docs.display()),
        )
        .unwrap();
        // kept by default
        let r = s.delete_profile(two, false, "x").unwrap();
        assert!(r.wiped.is_empty() && f2.is_dir());
        let three = s.create_profile("c").unwrap();
        let f3 = docs.join("fruitcraft-profile-3");
        fs::create_dir_all(&f3).unwrap();
        fs::write(
            s.game_info_file(three),
            format!("profile=3\nfolder={}\n", f3.display()),
        )
        .unwrap();
        let r = s.delete_profile(three, true, "x").unwrap();
        assert_eq!(r.wiped, vec![f3.clone()]);
        assert!(!f3.exists() && !s.game_info_file(three).exists());
        // another profile pointing at the plain folder never touches it
        let four = s.create_profile("d").unwrap();
        fs::write(
            s.game_info_file(four),
            format!("profile=4\nfolder={}\n", docs.display()),
        )
        .unwrap();
        let r = s.delete_profile(four, true, "x").unwrap();
        assert!(r.wiped.is_empty() && docs.join("settings.txt").is_file());
        // profile 1 = plain Documents: only the game's account files go
        let r = s.delete_profile(1, true, "fresh").unwrap();
        assert_eq!(r.wiped, vec![docs.join("settings.txt")]);
        assert!(docs.join("other.doc").is_file() && docs.is_dir());
        assert_eq!(r.created, Some(5));
        fs::remove_dir_all(&d).unwrap();
        fs::remove_dir_all(&docs).unwrap();
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("1440x810"), Some((1440, 810)));
        assert_eq!(parse_size(" ۱۲۸۰ × ۷۲۰ "), Some((1280, 720)));
        assert_eq!(parse_size("100 50"), Some(MIN_SIZE));
        assert_eq!(parse_size("1280"), None);
        assert_eq!(parse_size("a x b"), None);
        assert_eq!(parse_size("1 2 3"), None);
    }

    #[test]
    fn name_cleaning() {
        assert_eq!(clean_name("a\nb"), "a b");
        assert_eq!(clean_name(&"x".repeat(50)).chars().count(), MAX_NAME_CHARS);
        assert_eq!(clean_name("   "), "");
    }
}
