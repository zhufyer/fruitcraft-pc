//! Which game server to use.
//!
//! The game itself picks the server from the computer's timezone (+03:30 ->
//! Iran). That breaks for players abroad, behind a VPN, or with a PC clock set
//! to another zone: the client asks the wrong host and the loading scene never
//! finishes. The launcher therefore lets the player choose, and its "Auto"
//! mode keeps the game's own preference only when that host really answers.

/// What the player selected in the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerChoice {
    Iran,
    Auto,
    Global,
}

impl ServerChoice {
    #[allow(dead_code)] // tests
    pub const ALL: [ServerChoice; 3] =
        [ServerChoice::Iran, ServerChoice::Auto, ServerChoice::Global];

    /// Value stored in `server.txt` (same file format as the Linux launcher).
    pub fn as_str(self) -> &'static str {
        match self {
            ServerChoice::Iran => "mycountry",
            ServerChoice::Auto => "auto",
            ServerChoice::Global => "global",
        }
    }

    /// Accepts the current words and the digits written by launcher 0.1.13
    /// (0 = Iran, 1 = Auto, 2 = Global).
    pub fn parse(s: &str) -> Option<ServerChoice> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mycountry" | "iran" | "0" => Some(ServerChoice::Iran),
            "auto" | "1" => Some(ServerChoice::Auto),
            "global" | "2" => Some(ServerChoice::Global),
            _ => None,
        }
    }
}

/// A concrete back-end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Server {
    Iran,
    Global,
}

impl Server {
    pub fn host(self) -> &'static str {
        match self {
            Server::Iran => "iran.fruitcraft.ir",
            Server::Global => "global.fruitcraft.co",
        }
    }

    /// Value of `FRUITCRAFT_SERVER` understood by `data/main.lua`.
    pub fn env_value(self) -> &'static str {
        match self {
            Server::Iran => "mycountry",
            Server::Global => "global",
        }
    }

    pub fn other(self) -> Server {
        match self {
            Server::Iran => Server::Global,
            Server::Global => Server::Iran,
        }
    }
}

/// Outcome of resolving a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolution {
    pub server: Server,
    /// Whether `server` answered the probe.
    pub reachable: bool,
}

/// Resolves the player's choice. `probe` returns whether a host answers.
///
/// * Iran / Global: that server, probed so the UI can warn.
/// * Auto: the game's own preference (Iran when the PC clock is on Iran time,
///   otherwise Global) when it answers, else the other one when *it* answers,
///   else the preference (the launch is not blocked; the UI warns).
pub fn resolve(
    choice: ServerChoice,
    clock_in_iran: bool,
    probe: impl Fn(Server) -> bool,
) -> Resolution {
    match choice {
        ServerChoice::Iran => Resolution {
            server: Server::Iran,
            reachable: probe(Server::Iran),
        },
        ServerChoice::Global => Resolution {
            server: Server::Global,
            reachable: probe(Server::Global),
        },
        ServerChoice::Auto => {
            let preferred = if clock_in_iran {
                Server::Iran
            } else {
                Server::Global
            };
            if probe(preferred) {
                Resolution {
                    server: preferred,
                    reachable: true,
                }
            } else if probe(preferred.other()) {
                Resolution {
                    server: preferred.other(),
                    reachable: true,
                }
            } else {
                Resolution {
                    server: preferred,
                    reachable: false,
                }
            }
        }
    }
}

/// Iran Standard Time is UTC+03:30 all year (no DST since 2022).
/// `bias_minutes` uses the Win32 convention: UTC = local + bias.
pub fn is_iran_bias(bias_minutes: i32) -> bool {
    bias_minutes == -210
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn parse_roundtrip_and_legacy_digits() {
        for c in ServerChoice::ALL {
            assert_eq!(ServerChoice::parse(c.as_str()), Some(c));
        }
        assert_eq!(ServerChoice::parse("0\r\n"), Some(ServerChoice::Iran));
        assert_eq!(ServerChoice::parse("1"), Some(ServerChoice::Auto));
        assert_eq!(ServerChoice::parse("2"), Some(ServerChoice::Global));
        assert_eq!(ServerChoice::parse("GLOBAL"), Some(ServerChoice::Global));
        assert_eq!(ServerChoice::parse("x"), None);
    }

    #[test]
    fn explicit_choice_is_never_switched() {
        let r = resolve(ServerChoice::Iran, false, |_| false);
        assert_eq!(
            r,
            Resolution {
                server: Server::Iran,
                reachable: false
            }
        );
        let r = resolve(ServerChoice::Global, true, |s| s == Server::Global);
        assert_eq!(
            r,
            Resolution {
                server: Server::Global,
                reachable: true
            }
        );
    }

    #[test]
    fn auto_prefers_clock_then_falls_back() {
        let asked = RefCell::new(Vec::new());
        let r = resolve(ServerChoice::Auto, true, |s| {
            asked.borrow_mut().push(s);
            true
        });
        assert_eq!(r.server, Server::Iran);
        assert_eq!(*asked.borrow(), vec![Server::Iran]); // no needless second probe

        let r = resolve(ServerChoice::Auto, true, |s| s == Server::Global);
        assert_eq!(
            r,
            Resolution {
                server: Server::Global,
                reachable: true
            }
        );

        let r = resolve(ServerChoice::Auto, false, |s| s == Server::Iran);
        assert_eq!(
            r,
            Resolution {
                server: Server::Iran,
                reachable: true
            }
        );

        let r = resolve(ServerChoice::Auto, false, |_| false);
        assert_eq!(
            r,
            Resolution {
                server: Server::Global,
                reachable: false
            }
        );
    }

    #[test]
    fn iran_bias() {
        assert!(is_iran_bias(-210));
        assert!(!is_iran_bias(-270));
        assert!(!is_iran_bias(0));
    }
}
