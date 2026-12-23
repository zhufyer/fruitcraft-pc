//! Fruitcraft PC launcher for Windows.
//!
//! * profile picker with four profiles, drawn right-to-left with the game's
//!   own splash art and fonts
//! * server switch: Iran / Auto / Global (`FRUITCRAFT_SERVER` for the game)
//! * starts the Solar2D runtime (`engine\Corona.Shell.exe data\main.lua`),
//!   keeps an eye on its window, and returns to the picker when it exits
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

mod art;
mod graphics;
mod layout;
mod log;
mod paths;
mod server;
mod settings;
mod strings;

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
