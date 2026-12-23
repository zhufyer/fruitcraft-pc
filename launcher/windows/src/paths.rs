//! Where everything lives.
//!
//! Package layout (the zip):
//! ```text
//! Fruitcraft.exe
//! engine\Corona.Shell.exe (+ Solar2D runtime DLLs, Resources\)
//! engine-softgl\           same engine + Mesa llvmpipe opengl32.dll (0.2.1+)
//! data\main.lua            desktop bootstrap
//! data\main.lu, *.lu, ...  original game bytecode and assets
//! ```
//! The 0.1.x zips nested this in a `game\` folder; that layout is accepted too.
use std::fs;
use std::path::{Path, PathBuf};

/// Fewest original `.lu` modules a complete data folder has (the APK ships 363).
pub const MIN_BYTECODE_MODULES: usize = 300;

#[derive(Clone, Debug)]
pub struct Install {
    /// Folder of Fruitcraft.exe.
    #[allow(dead_code)] // diagnostics and tests
    pub exe_dir: PathBuf,
    /// Game data folder (contains main.lua + main.lu).
    pub data_dir: PathBuf,
    /// `Corona.Shell.exe`.
    pub engine_exe: PathBuf,
    /// `engine-softgl\Corona.Shell.exe`, when the software-OpenGL twin is complete.
    pub softgl_exe: Option<PathBuf>,
}

impl Install {
    pub fn main_lua(&self) -> PathBuf {
        self.data_dir.join("main.lua")
    }

    /// The engine to start: the software-OpenGL twin or the normal one.
    pub fn engine_for(&self, software_gl: bool) -> &Path {
        match (&self.softgl_exe, software_gl) {
            (Some(p), true) => p,
            _ => &self.engine_exe,
        }
    }
}

/// Locates and validates the game next to the launcher. The error is a
/// human-readable list of what is missing (shown in the install-broken alert).
pub fn locate(exe_dir: &Path) -> Result<Install, String> {
    let roots = [exe_dir.to_path_buf(), exe_dir.join("game")];
    let root = roots
        .iter()
        .find(|r| r.join("data").join("main.lua").is_file())
        .cloned()
        .unwrap_or_else(|| exe_dir.to_path_buf());

    let data_dir = root.join("data");
    let engine_exe = root.join("engine").join("Corona.Shell.exe");
    let mut missing = Vec::new();
    if !data_dir.join("main.lua").is_file() {
        missing.push(format!("{}", data_dir.join("main.lua").display()));
    }
    if !data_dir.join("main.lu").is_file() {
        missing.push(format!("{}", data_dir.join("main.lu").display()));
    }
    let modules = count_bytecode(&data_dir);
    if modules < MIN_BYTECODE_MODULES {
        missing.push(format!(
            "{} ({modules} .lu < {MIN_BYTECODE_MODULES})",
            data_dir.display()
        ));
    }
    for f in [
        "Corona.Shell.exe",
        "CoronaLabs.Corona.Native.dll",
        "lua.dll",
    ] {
        let p = root.join("engine").join(f);
        if !p.is_file() {
            missing.push(format!("{}", p.display()));
        }
    }
    let softgl = root.join("engine-softgl");
    let softgl_exe = [
        "Corona.Shell.exe",
        "CoronaLabs.Corona.Native.dll",
        "opengl32.dll",
        "libgallium_wgl.dll",
    ]
    .iter()
    .all(|f| softgl.join(f).is_file())
    .then(|| softgl.join("Corona.Shell.exe"));
    if missing.is_empty() {
        Ok(Install {
            exe_dir: exe_dir.to_path_buf(),
            data_dir,
            engine_exe,
            softgl_exe,
        })
    } else {
        Err(missing.join("\n"))
    }
}

fn count_bytecode(dir: &Path) -> usize {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("lu"))
                })
                .count()
        })
        .unwrap_or(0)
}

/// `%APPDATA%\Fruitcraft` (falls back to a folder next to the exe).
pub fn settings_dir(appdata: Option<PathBuf>, exe_dir: &Path) -> PathBuf {
    match appdata {
        Some(a) if a.is_absolute() => a.join("Fruitcraft"),
        _ => exe_dir.join("userdata"),
    }
}

/// Log folder: next to the exe when writable (where players look for it),
/// otherwise `%LOCALAPPDATA%\Fruitcraft\logs`, otherwise the settings folder.
pub fn log_dir(exe_dir: &Path, local_appdata: Option<PathBuf>, settings_dir: &Path) -> PathBuf {
    if is_writable(exe_dir) {
        return exe_dir.to_path_buf();
    }
    if let Some(l) = local_appdata.filter(|l| l.is_absolute()) {
        let d = l.join("Fruitcraft").join("logs");
        if fs::create_dir_all(&d).is_ok() && is_writable(&d) {
            return d;
        }
    }
    let _ = fs::create_dir_all(settings_dir);
    settings_dir.to_path_buf()
}

pub fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".fruitcraft-write-test-{}", std::process::id()));
    match fs::write(&probe, b"") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_install(root: &Path, modules: usize) {
        let data = root.join("data");
        let engine = root.join("engine");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&engine).unwrap();
        fs::write(data.join("main.lua"), "").unwrap();
        fs::write(data.join("main.lu"), "").unwrap();
        for i in 0..modules {
            fs::write(data.join(format!("M{i}.lu")), "").unwrap();
        }
        for f in [
            "Corona.Shell.exe",
            "CoronaLabs.Corona.Native.dll",
            "lua.dll",
        ] {
            fs::write(engine.join(f), "").unwrap();
        }
    }

    #[test]
    fn flat_and_nested_layouts() {
        let base = std::env::temp_dir().join(format!("fcpaths-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let flat = base.join("flat");
        fake_install(&flat, 310);
        let i = locate(&flat).unwrap();
        assert_eq!(i.data_dir, flat.join("data"));
        assert_eq!(i.engine_exe, flat.join("engine").join("Corona.Shell.exe"));
        assert!(i.softgl_exe.is_none());
        assert_eq!(
            i.engine_for(true),
            flat.join("engine").join("Corona.Shell.exe")
        );
        let soft = flat.join("engine-softgl");
        fs::create_dir_all(&soft).unwrap();
        for f in [
            "Corona.Shell.exe",
            "CoronaLabs.Corona.Native.dll",
            "opengl32.dll",
            "libgallium_wgl.dll",
        ] {
            fs::write(soft.join(f), "").unwrap();
        }
        let i = locate(&flat).unwrap();
        assert_eq!(i.engine_for(true), soft.join("Corona.Shell.exe"));
        assert_eq!(
            i.engine_for(false),
            flat.join("engine").join("Corona.Shell.exe")
        );

        let nested = base.join("nested");
        fake_install(&nested.join("game"), 310);
        let i = locate(&nested).unwrap();
        assert_eq!(i.data_dir, nested.join("game").join("data"));

        let broken = base.join("broken");
        fake_install(&broken, 3);
        fs::remove_file(broken.join("engine/lua.dll")).unwrap();
        let err = locate(&broken).unwrap_err();
        assert!(err.contains("lua.dll") && err.contains(".lu <"));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn settings_dir_fallback() {
        let exe = Path::new("/opt/fc");
        assert_eq!(settings_dir(None, exe), exe.join("userdata"));
        assert_eq!(
            settings_dir(Some(PathBuf::from("rel")), exe),
            exe.join("userdata")
        );
        let abs = std::env::temp_dir();
        assert_eq!(settings_dir(Some(abs.clone()), exe), abs.join("Fruitcraft"));
    }
}
