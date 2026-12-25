//! `debug.config` next to the launcher files: the debug-mode switches the
//! bootstrap reads at game start (see the commented file itself). The
//! launcher's Settings -> Debug page edits the same file in place, keeping
//! every comment.
use std::fs;
use std::io;
use std::path::Path;

pub const FILE: &str = "debug.config";
/// The shipped file (all comments, debug mode off).
pub const DEFAULT_TEXT: &str = include_str!("../../debug.config");

/// The on/off switches, in the order the settings page shows them.
pub const TOGGLES: [&str; 9] = [
    "console",
    "network",
    "network_bodies",
    "values",
    "scenes",
    "errors",
    "print",
    "log_to_file",
    "mask_secrets",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugConfig {
    pub enabled: bool,
    pub console: bool,
    pub network: bool,
    pub network_bodies: bool,
    pub values: bool,
    pub scenes: bool,
    pub errors: bool,
    pub print: bool,
    pub log_to_file: bool,
    pub verbose: u8,
    pub mask_secrets: bool,
    /// The workbench's Lua console may run code in the game (local process
    /// only). Off by default; not on the settings grid (debug.config or the
    /// console's own button).
    pub lua_console: bool,
}

impl Default for DebugConfig {
    fn default() -> Self {
        DebugConfig {
            enabled: false,
            console: true,
            network: true,
            network_bodies: false,
            values: true,
            scenes: true,
            errors: true,
            print: false,
            log_to_file: true,
            verbose: 1,
            mask_secrets: true,
            lua_console: false,
        }
    }
}

impl DebugConfig {
    pub fn get(&self, key: &str) -> bool {
        match key {
            "enabled" => self.enabled,
            "console" => self.console,
            "network" => self.network,
            "network_bodies" => self.network_bodies,
            "values" => self.values,
            "scenes" => self.scenes,
            "errors" => self.errors,
            "print" => self.print,
            "log_to_file" => self.log_to_file,
            "mask_secrets" => self.mask_secrets,
            "lua_console" => self.lua_console,
            _ => false,
        }
    }

    fn set_flag(&mut self, key: &str, on: bool) {
        match key {
            "enabled" => self.enabled = on,
            "console" => self.console = on,
            "network" => self.network = on,
            "network_bodies" => self.network_bodies = on,
            "values" => self.values = on,
            "scenes" => self.scenes = on,
            "errors" => self.errors = on,
            "print" => self.print = on,
            "log_to_file" => self.log_to_file = on,
            "mask_secrets" => self.mask_secrets = on,
            "lua_console" => self.lua_console = on,
            _ => {}
        }
    }

    /// The debug workbench (console, game, inspector) opens with the game.
    pub fn wants_console(&self) -> bool {
        self.enabled && self.console
    }

    /// The workbench's Lua console may evaluate code.
    pub fn lua_eval(&self) -> bool {
        self.enabled && self.lua_console
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    }
}

/// `key = value` with `#` / `;` comments, like the bootstrap reads it.
fn key_value(line: &str) -> Option<(&str, &str)> {
    let body = line.split(['#', ';']).next().unwrap_or("");
    let (k, v) = body.split_once('=')?;
    let k = k.trim();
    (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some((k, v.trim()))
}

pub fn parse(text: &str) -> DebugConfig {
    let mut c = DebugConfig::default();
    for line in text.lines() {
        let Some((k, v)) = key_value(line) else {
            continue;
        };
        if k == "verbose" {
            if let Ok(n) = v.parse::<i64>() {
                c.verbose = n.clamp(0, 3) as u8;
            }
        } else if let Some(b) = parse_bool(v) {
            c.set_flag(k, b);
        }
    }
    c
}

pub fn load(path: &Path) -> DebugConfig {
    fs::read_to_string(path)
        .map(|t| parse(&t))
        .unwrap_or_default()
}

/// The text with `key` set to `value` (the line keeps its comment; a missing
/// key is appended).
pub fn with_value(text: &str, key: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut found = false;
    for line in text.split_inclusive('\n') {
        if !found && key_value(line).is_some_and(|(k, _)| k == key) {
            found = true;
            let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
            let comment = line
                .find(['#', ';'])
                .map(|i| format!("   {}", line[i..].trim_end()))
                .unwrap_or_default();
            let eol = if line.ends_with("\r\n") {
                "\r\n"
            } else if line.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            out.push_str(&format!("{indent}{key} = {value}{comment}{eol}"));
        } else {
            out.push_str(line);
        }
    }
    if !found {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("{key} = {value}\n"));
    }
    out
}

/// Writes one switch into the file (created from the shipped text when it is
/// missing) and returns the new settings.
pub fn save(path: &Path, key: &str, value: &str) -> io::Result<DebugConfig> {
    let text = fs::read_to_string(path).unwrap_or_else(|_| DEFAULT_TEXT.to_string());
    let text = with_value(&text, key, value);
    fs::write(path, &text)?;
    Ok(parse(&text))
}

#[allow(dead_code)] // tests
pub fn save_flag(path: &Path, key: &str, on: bool) -> io::Result<DebugConfig> {
    save(path, key, if on { "1" } else { "0" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_file_is_off_with_documented_defaults() {
        let c = parse(DEFAULT_TEXT);
        assert_eq!(c, DebugConfig::default());
        assert!(!c.enabled && !c.wants_console());
        assert!(!c.lua_console && !c.lua_eval());
        for key in TOGGLES
            .iter()
            .chain(["enabled", "verbose", "lua_console"].iter())
        {
            assert!(
                DEFAULT_TEXT
                    .lines()
                    .any(|l| key_value(l).is_some_and(|(k, _)| k == *key)),
                "{key} missing from debug.config"
            );
        }
    }

    #[test]
    fn editing_keeps_comments() {
        let t = "# head\nenabled = 0   # master\r\nverbose=1\n";
        let t2 = with_value(t, "enabled", "1");
        assert_eq!(t2, "# head\nenabled = 1   # master\r\nverbose=1\n");
        let t3 = with_value(&t2, "verbose", "3");
        assert!(t3.ends_with("verbose = 3\n"));
        let t4 = with_value(&t3, "print", "1");
        assert!(t4.ends_with("print = 1\n"));
        let c = parse(&t4);
        assert!(c.enabled && c.print && c.verbose == 3);
        assert_eq!(parse("verbose = 9").verbose, 3);
        assert!(!parse("enabled = maybe").enabled);
    }

    #[test]
    fn save_creates_the_file() {
        let d = std::env::temp_dir().join(format!("fcdbg-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join(FILE);
        let _ = fs::remove_file(&p);
        assert!(!load(&p).enabled);
        let c = save_flag(&p, "enabled", true).unwrap();
        assert!(c.enabled && c.wants_console());
        assert!(!c.lua_eval());
        let c = save_flag(&p, "lua_console", true).unwrap();
        assert!(c.lua_eval());
        let text = fs::read_to_string(&p).unwrap();
        assert!(text.contains("FA:") && text.contains("enabled = 1"));
        assert!(load(&p).enabled);
        fs::remove_dir_all(&d).unwrap();
    }
}
