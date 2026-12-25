//! Win32 front end: entry point, panic reporting, single instance.
mod alert;
mod bridge;
mod console;
mod engine;
mod gdi;
mod glprobe;
mod http;
mod probe;
mod shell;
mod sys;
mod ui;
mod wide;
mod workbench;

use crate::paths;
use crate::settings::Settings;
use crate::{logf, strings};
use std::env;
use std::path::PathBuf;

pub fn run() -> i32 {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let settings_dir = paths::settings_dir(env::var_os("APPDATA").map(PathBuf::from), &exe_dir);
    let log_dir = paths::log_dir(
        &exe_dir,
        env::var_os("LOCALAPPDATA").map(PathBuf::from),
        &settings_dir,
    );
    crate::log::init(&log_dir.join("fruitcraft.log"));
    install_panic_hook();
    logf!(
        "=== Fruitcraft launcher {} start; exe dir: {}; settings: {}; logs: {} ===",
        env!("CARGO_PKG_VERSION"),
        exe_dir.display(),
        settings_dir.display(),
        log_dir.display()
    );

    let Some(_instance) = sys::SingleInstance::acquire() else {
        logf!("another launcher is already running");
        if !ui::activate_existing() {
            alert::info(std::ptr::null_mut(), strings::ALREADY_RUNNING);
        }
        return 0;
    };

    let install = match paths::locate(&exe_dir) {
        Ok(i) => i,
        Err(missing) => {
            logf!("installation incomplete:\n{missing}");
            alert::error(std::ptr::null_mut(), &strings::install_broken(&missing));
            return 1;
        }
    };
    logf!(
        "data: {}; engine: {}",
        install.data_dir.display(),
        install.engine_exe.display()
    );

    let settings = Settings::load(&settings_dir);
    logf!(
        "settings: profile {}, server {}, graphics {} (software OpenGL engine {})",
        settings.selected,
        settings.server.as_str(),
        settings.graphics.as_str(),
        if install.softgl_exe.is_some() {
            "present"
        } else {
            "missing"
        }
    );
    let code = ui::run(ui::Context {
        install,
        settings,
        log_dir,
    });
    logf!("launcher exit ({code})");
    code
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info.to_string();
        logf!("PANIC: {msg}");
        alert::error(std::ptr::null_mut(), &strings::internal_error(&msg));
    }));
}
