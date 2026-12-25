//! Fruitcraft PC launcher for Windows.
//!
//! * borderless dark launcher window, right-to-left, with the game's own art
//!   and the Vazirmatn font: profiles sidebar, home / account / settings tabs
//! * every profile is a separate game account (own save folder and device id);
//!   the account tab shows its recovery code and backs it up / restores it
//! * server switch: Iran / Auto / Global (`FRUITCRAFT_SERVER` for the game)
//! * starts the Solar2D runtime (`engine\Corona.Shell.exe data\main.lua`),
//!   makes its window borderless (full screen or a large window, F11 toggles)
//!   with Fruitcraft's icon, and comes back when the game exits
//! * software OpenGL fallback (`engine-softgl\`, Mesa llvmpipe) when the PC has
//!   no OpenGL 2.1 driver, chosen automatically or by the player
//! * logs to `fruitcraft.log`
//!
//! The platform-independent parts (settings, layout, server choice, image
//! handling, logging) compile and are unit-tested on any OS; the Win32 parts
//! live in `win/`.
#![cfg_attr(windows, windows_subsystem = "windows")]
// The shared modules are only used by the Windows front end.
#![cfg_attr(not(windows), allow(dead_code))]

mod account;
mod art;
mod debugcfg;
mod debuglog;
mod devbridge;
mod geom;
mod graphics;
mod json;
mod layout;
mod log;
mod paths;
mod placement;
mod server;
mod settings;
mod snapshot;
mod strings;
mod update;

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    std::process::exit(win::run());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Fruitcraft.exe is the Windows launcher. On Linux use launcher/linux/Fruitcraft.");
    std::process::exit(2);
}
