//! Installing and removing Fruitcraft PC for the current user.
//!
//! ```text
//! %LOCALAPPDATA%\Programs\Fruitcraft PC\      default folder (no admin rights)
//!   Fruitcraft.exe, engine\, engine-softgl\, data\, ...   the portable package
//!   uninstall.exe                              this program without the package
//!   install-manifest.txt                       every file installed (for removal)
//! HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FruitcraftPC
//!                                              "Installed apps" / Add-Remove entry
//! Desktop\Fruitcraft.lnk, Start menu\Programs\Fruitcraft.lnk
//! ```
//! Game saves and the launcher settings (`%APPDATA%\Fruitcraft`, the engine's
//! own Documents folder) are not touched by an uninstall unless asked.
use crate::payload::{self, Entry, Span};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub const APP_NAME: &str = "Fruitcraft PC";
pub const SHORTCUT_NAME: &str = "Fruitcraft";
pub const MANIFEST: &str = "install-manifest.txt";
pub const UNINSTALLER: &str = "uninstall.exe";
pub const LAUNCHER: &str = "Fruitcraft.exe";
pub const UNINSTALL_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FruitcraftPC";

#[derive(Clone, Debug)]
pub struct Options {
    pub dir: PathBuf,
    pub desktop: bool,
    pub start_menu: bool,
}

/// Progress shared with the window: per-mille done + current file.
#[derive(Default)]
pub struct Progress {
    pub permille: AtomicU32,
    pub file: std::sync::Mutex<String>,
}

impl Progress {
    fn set(&self, done: u64, total: u64, file: &str) {
        let p = (done * 1000).checked_div(total).unwrap_or(0).min(1000);
        self.permille.store(p as u32, Ordering::Relaxed);
        if let Ok(mut f) = self.file.lock() {
            file.clone_into(&mut f);
        }
    }
}

/// `%LOCALAPPDATA%\Programs\Fruitcraft PC`.
pub fn default_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join(APP_NAME)
}

/// A chosen parent folder gets the app's own sub folder.
pub fn with_app_folder(chosen: &Path) -> PathBuf {
    if chosen.file_name().is_some_and(|n| n == APP_NAME) {
        chosen.to_path_buf()
    } else {
        chosen.join(APP_NAME)
    }
}

/// The package of this setup program.
pub struct Package {
    pub exe: PathBuf,
    pub span: Span,
    pub entries: Vec<Entry>,
}

impl Package {
    pub fn open_self() -> io::Result<Option<Package>> {
        let exe = std::env::current_exe()?;
        let mut f = File::open(&exe)?;
        let Some(span) = payload::find(&mut f)? else {
            return Ok(None);
        };
        let entries = payload::entries(&mut f, span)?;
        Ok(Some(Package { exe, span, entries }))
    }

    pub fn total_size(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }
}

fn err(msg: impl Into<String>) -> io::Error {
    io::Error::other(msg.into())
}

/// Files of an earlier install, from its manifest.
pub fn read_manifest(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join(MANIFEST))
        .map(|t| {
            t.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .filter(|l| payload::safe_relative(l).is_some())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Files the player may have changed: an existing copy is kept on reinstall
/// and update (only installed when missing).
pub const KEEP_IF_PRESENT: [&str; 1] = ["debug.config"];

/// True when a file is in use (a running launcher or game).
fn locked(path: &Path) -> bool {
    path.is_file() && fs::OpenOptions::new().append(true).open(path).is_err()
}

const PROGRAMS: [&str; 3] = [
    LAUNCHER,
    "engine/Corona.Shell.exe",
    "engine-softgl/Corona.Shell.exe",
];

/// Waits until the launcher and the game in `dir` are closed (or `limit`).
pub fn wait_unlocked(dir: &Path, limit: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        if !PROGRAMS.iter().any(|f| locked(&dir.join(f))) {
            return true;
        }
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// Copies the package into `opts.dir`, writes the uninstaller, the manifest,
/// the uninstall entry and the shortcuts.
pub fn install(pkg: &Package, opts: &Options, progress: &Progress) -> io::Result<()> {
    let dir = &opts.dir;
    if !dir.is_absolute() {
        return Err(err(format!("not an absolute folder: {}", dir.display())));
    }
    for f in [
        LAUNCHER,
        "engine/Corona.Shell.exe",
        "engine-softgl/Corona.Shell.exe",
    ] {
        if locked(&dir.join(f)) {
            return Err(err(crate::strings::CLOSE_GAME_FIRST));
        }
    }
    fs::create_dir_all(dir)?;
    let old = read_manifest(dir);

    let total = pkg.total_size().max(1);
    let mut done = 0u64;
    let mut f = File::open(&pkg.exe)?;
    for e in &pkg.entries {
        progress.set(done, total, &e.path);
        let rel = payload::safe_relative(&e.path).ok_or_else(|| err("unsafe path"))?;
        let dest = dir.join(rel);
        if KEEP_IF_PRESENT.contains(&e.path.as_str()) && dest.is_file() {
            done += e.size;
            continue;
        }
        payload::extract(&mut f, pkg.span, e, &dest)
            .map_err(|x| err(format!("{}: {x}", e.path)))?;
        done += e.size;
    }
    progress.set(total, total, UNINSTALLER);
    remove_leftovers(
        dir,
        &pkg.entries
            .iter()
            .map(|e| e.path.clone())
            .collect::<Vec<_>>(),
    );

    // files of the old version that the new one no longer has
    let new: std::collections::HashSet<&str> =
        pkg.entries.iter().map(|e| e.path.as_str()).collect();
    for o in old.iter().filter(|o| !new.contains(o.as_str())) {
        if let Some(rel) = payload::safe_relative(o) {
            let _ = fs::remove_file(dir.join(rel));
        }
    }
    remove_empty_dirs(dir);

    // uninstaller = this program without the package
    write_uninstaller(&pkg.exe, pkg.span, &dir.join(UNINSTALLER))?;
    let mut manifest = String::from("# Fruitcraft PC install manifest (used by uninstall.exe)\n");
    for e in &pkg.entries {
        manifest.push_str(&e.path);
        manifest.push('\n');
    }
    fs::write(dir.join(MANIFEST), manifest)?;

    #[cfg(windows)]
    {
        let kb = (pkg.total_size() / 1024).min(u32::MAX as u64) as u32;
        crate::winsys::register_uninstall(dir, kb)?;
        crate::winsys::shortcuts(dir, opts.desktop, opts.start_menu)?;
    }
    progress.set(total, total, "");
    Ok(())
}

/// Replaced files that were still in use (`*.fcsetup-old`) and interrupted
/// extractions (`*.fcsetup-part`).
fn remove_leftovers(dir: &Path, files: &[String]) {
    for f in files {
        if let Some(rel) = payload::safe_relative(f) {
            let p = dir.join(rel);
            for ext in [payload::OLD_EXT, "fcsetup-part"] {
                let x = p.with_extension(ext);
                if x.is_file() {
                    let _ = fs::remove_file(&x);
                }
            }
        }
    }
}

fn write_uninstaller(setup: &Path, span: Span, dest: &Path) -> io::Result<()> {
    let mut src = File::open(setup)?;
    let mut out = File::create(dest)?;
    let copied = io::copy(&mut io::Read::take(&mut src, span.offset), &mut out)?;
    if copied != span.offset {
        return Err(err("could not write the uninstaller"));
    }
    Ok(())
}

/// Removes empty folders below `dir` (deepest first), not `dir` itself.
fn remove_empty_dirs(dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            remove_empty_dirs(&p);
            let _ = fs::remove_dir(&p);
        }
    }
}

/// Removes the installed files, the uninstall entry and the shortcuts.
/// `remove_data` also removes the launcher settings (`%APPDATA%\Fruitcraft`).
/// The running uninstaller itself is removed by `finish_uninstall`.
pub fn uninstall(dir: &Path, remove_data: bool, progress: &Progress) -> io::Result<()> {
    if !dir.join(MANIFEST).is_file() {
        return Err(err(format!(
            "{} {}",
            crate::strings::NOT_INSTALLED,
            dir.display()
        )));
    }
    for f in [
        LAUNCHER,
        "engine/Corona.Shell.exe",
        "engine-softgl/Corona.Shell.exe",
    ] {
        if locked(&dir.join(f)) {
            return Err(err(crate::strings::CLOSE_GAME_FIRST));
        }
    }
    let files = read_manifest(dir);
    remove_leftovers(dir, &files);
    let total = files.len().max(1) as u64;
    for (i, f) in files.iter().enumerate() {
        progress.set(i as u64, total, f);
        if let Some(rel) = payload::safe_relative(f) {
            let _ = fs::remove_file(dir.join(rel));
        }
    }
    // what the launcher and the game write next to themselves
    for f in [
        "fruitcraft.log",
        "fruitcraft.log.old",
        "fruitcraft-engine.log",
        "fruitcraft-engine.log.old",
        "fruitcraft-debug.log",
        "fruitcraft-debug.log.old",
        "fruitcraft-console-history.txt",
        MANIFEST,
    ] {
        let _ = fs::remove_file(dir.join(f));
    }
    // the debug workbench's exports (only the files it names itself)
    if let Ok(rd) = fs::read_dir(dir.join("exports")) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("fruitcraft-") {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    remove_empty_dirs(dir);
    #[cfg(windows)]
    {
        crate::winsys::unregister_uninstall();
        crate::winsys::remove_shortcuts();
    }
    if remove_data {
        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            let _ = fs::remove_dir_all(appdata.join("Fruitcraft"));
        }
    }
    progress.set(total, total, "");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders() {
        let d = default_dir();
        assert!(d.ends_with(Path::new("Programs").join(APP_NAME)));
        let p = Path::new("/games");
        assert_eq!(with_app_folder(p), p.join(APP_NAME));
        assert_eq!(with_app_folder(&p.join(APP_NAME)), p.join(APP_NAME));
    }

    #[test]
    fn manifest_and_cleanup() {
        let base = std::env::temp_dir().join(format!("fcinst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("data/sub")).unwrap();
        fs::write(base.join("data/sub/a.txt"), "a").unwrap();
        fs::write(base.join("keep.txt"), "user file").unwrap();
        fs::write(base.join(MANIFEST), "# x\ndata/sub/a.txt\n../evil\n").unwrap();
        assert_eq!(read_manifest(&base), vec!["data/sub/a.txt".to_string()]);
        let p = Progress::default();
        uninstall(&base, false, &p).unwrap();
        assert!(!base.join("data").exists(), "empty folders removed");
        assert!(
            base.join("keep.txt").exists(),
            "files not installed are kept"
        );
        assert!(
            uninstall(&base, false, &p).is_err(),
            "no manifest: not installed"
        );
        fs::remove_dir_all(&base).unwrap();
    }
}
