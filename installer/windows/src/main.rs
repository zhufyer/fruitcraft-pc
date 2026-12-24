//! Fruitcraft PC Setup: installs the game for the current user (no admin
//! rights) and removes it again.
//!
//! ```text
//! fruitcraft-setup.exe                         the setup window
//! fruitcraft-setup.exe --silent [--dir D] [--no-desktop] [--no-startmenu] [--launch]
//! fruitcraft-setup.exe --silent --update --launch --wait-pid P --dir D
//!                         launcher auto-update: waits for the launcher to close,
//!                         keeps shortcuts as they are, logs to %TEMP%\FruitcraftUpdate\setup.log
//! uninstall.exe --uninstall [--silent] [--dir D] [--remove-data]
//! fruitcraft-setup.exe --page options|finish  open the window on a page (screenshots)
//! ```
//! Exit codes (silent): 0 done, 1 failed, 2 nothing to do (no package / not installed).
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

#[path = "../../../launcher/windows/src/art.rs"]
mod art;
#[path = "../../../launcher/windows/src/geom.rs"]
mod geom;
mod install;
mod payload;
mod strings;

#[cfg(windows)]
#[path = "../../../launcher/windows/src/win/gdi.rs"]
mod gdi;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod winsys;

use std::path::PathBuf;

pub struct Args {
    pub silent: bool,
    pub uninstall: bool,
    pub dir: Option<PathBuf>,
    pub desktop: bool,
    pub start_menu: bool,
    pub launch: bool,
    pub remove_data: bool,
    pub page: Option<String>,
    /// Started by the launcher's auto-update.
    pub update: bool,
    /// The launcher process to wait for (auto-update).
    pub wait_pid: Option<u32>,
}

pub fn parse(args: &[String]) -> Args {
    let has = |f: &str| {
        args.iter()
            .any(|a| a == f || a.eq_ignore_ascii_case(&f.replacen("--", "/", 1)))
    };
    let value = |f: &str| {
        args.iter()
            .position(|a| a == f)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    Args {
        silent: has("--silent") || has("-s"),
        uninstall: has("--uninstall"),
        dir: value("--dir").map(PathBuf::from),
        desktop: !has("--no-desktop") && !has("--no-shortcuts"),
        start_menu: !has("--no-startmenu") && !has("--no-shortcuts"),
        launch: has("--launch"),
        remove_data: has("--remove-data"),
        page: value("--page"),
        update: has("--update"),
        wait_pid: value("--wait-pid").and_then(|v| v.parse().ok()),
    }
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = parse(&args);
    let code = if a.silent { silent(&a) } else { ui::run(&a) };
    std::process::exit(code);
}

#[cfg(windows)]
fn installed_dir(a: &Args) -> Option<PathBuf> {
    if let Some(d) = &a.dir {
        return Some(d.clone());
    }
    let here = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if here.join(install::MANIFEST).is_file() {
        return Some(here);
    }
    winsys::installed_dir()
}

#[cfg(windows)]
fn silent(a: &Args) -> i32 {
    let progress = install::Progress::default();
    if a.uninstall {
        let Some(dir) = installed_dir(a) else {
            eprintln!("Fruitcraft PC is not installed");
            return 2;
        };
        return match install::uninstall(&dir, a.remove_data, &progress) {
            Ok(()) => {
                winsys::finish_uninstall(&dir);
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    let pkg = match install::Package::open_self() {
        Ok(Some(p)) => p,
        Ok(None) => return 2,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let opts = install::Options {
        dir: a
            .dir
            .clone()
            .or_else(winsys::installed_dir)
            .unwrap_or_else(install::default_dir),
        // an update keeps the shortcuts the player has (same folder, same target)
        desktop: a.desktop && !a.update,
        start_menu: a.start_menu && !a.update,
    };
    let log = |msg: &str| {
        if a.update {
            update_log(msg);
        }
    };
    if a.update {
        log(&format!(
            "update to {} into {}",
            env!("CARGO_PKG_VERSION"),
            opts.dir.display()
        ));
        // the launcher closes itself right after starting us
        if let Some(pid) = a.wait_pid {
            let gone = winsys::wait_process(pid, 60_000);
            log(&format!(
                "launcher pid {pid} {}",
                if gone {
                    "has exited"
                } else {
                    "still running after 60 s"
                }
            ));
        }
        if !install::wait_unlocked(&opts.dir, std::time::Duration::from_secs(60)) {
            log("the launcher / game is still running after 60 s");
        }
    }
    let result = install::install(&pkg, &opts, &progress);
    match result {
        Ok(()) => {
            log("installed");
            if a.launch {
                match winsys::launch(&opts.dir) {
                    Ok(()) => log("launcher started"),
                    Err(e) => log(&format!("starting the launcher failed: {e}")),
                }
            }
            0
        }
        Err(e) => {
            log(&format!("install failed: {e}"));
            eprintln!("{e}");
            if a.update && a.launch {
                // the old version is still there: bring the player back to it
                let _ = winsys::launch(&opts.dir);
            }
            1
        }
    }
}

/// `%TEMP%\FruitcraftUpdate\setup.log` (an update runs without a window).
#[cfg(windows)]
fn update_log(msg: &str) {
    use std::io::Write;
    let dir = std::env::temp_dir().join("FruitcraftUpdate");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("setup.log"))
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("fruitcraft-setup is the Windows installer.");
    std::process::exit(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args() {
        let v = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let a = parse(&v("--silent --dir C:\\x --no-desktop"));
        assert!(a.silent && !a.uninstall && !a.desktop && a.start_menu);
        assert_eq!(a.dir, Some(PathBuf::from("C:\\x")));
        let a = parse(&v("/UNINSTALL /silent"));
        assert!(a.uninstall && a.silent && a.desktop);
        let a = parse(&v("--page options"));
        assert_eq!(a.page.as_deref(), Some("options"));
        assert!(!a.update);
        let a = parse(&v("--silent --update --launch --wait-pid 42 --dir D"));
        assert!(a.update && a.launch && a.silent);
        assert_eq!(a.wait_pid, Some(42));
    }
}
