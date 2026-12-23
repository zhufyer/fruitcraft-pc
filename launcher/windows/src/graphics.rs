//! Which OpenGL the game runs on.
//!
//! The Solar2D runtime needs OpenGL 2.1. PCs without a real graphics driver
//! (Windows' own "GDI Generic" OpenGL 1.1, basic display adapters, remote
//! desktop, virtual machines) cannot start it. The package ships a second copy
//! of the engine in `engine-softgl\` with Mesa's llvmpipe `opengl32.dll` next
//! to it (Windows loads a program's own `opengl32.dll` first), which renders
//! on the CPU.
//!
//! `graphics.txt` in the settings folder: `auto` (default: check the driver,
//! fall back to software when it is not good enough) or `software`.

/// The player's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsChoice {
    Auto,
    Software,
}

impl GraphicsChoice {
    pub fn parse(s: &str) -> Option<GraphicsChoice> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(GraphicsChoice::Auto),
            "software" | "safe" => Some(GraphicsChoice::Software),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            GraphicsChoice::Auto => "auto",
            GraphicsChoice::Software => "software",
        }
    }

    #[allow(dead_code)] // tests
    pub fn toggled(self) -> GraphicsChoice {
        match self {
            GraphicsChoice::Auto => GraphicsChoice::Software,
            GraphicsChoice::Software => GraphicsChoice::Auto,
        }
    }
}

/// What the system OpenGL driver reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlInfo {
    pub version: String,
    pub renderer: String,
    pub vendor: String,
}

/// Lowest OpenGL version the Solar2D runtime accepts.
pub const MIN_GL: (u32, u32) = (2, 1);

/// "4.6.0 NVIDIA 551.23" -> (4, 6); "2.1 Mesa 23.0" -> (2, 1).
pub fn parse_gl_version(s: &str) -> Option<(u32, u32)> {
    let head = s.split_whitespace().next()?;
    let mut parts = head.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor: String = parts
        .next()
        .unwrap_or("0")
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    Some((major, minor.parse().unwrap_or(0)))
}

/// True when the system driver can run the game itself.
pub fn adequate(info: &GlInfo) -> bool {
    let generic = info.renderer.contains("GDI Generic");
    match parse_gl_version(&info.version) {
        Some(v) => v >= MIN_GL && !generic,
        None => false,
    }
}

/// Decides whether to start the software-OpenGL engine.
/// `probe` is `None` when no OpenGL context could be created at all.
pub fn use_software(
    choice: GraphicsChoice,
    softgl_available: bool,
    probe: Option<&GlInfo>,
) -> bool {
    if !softgl_available {
        return false;
    }
    match choice {
        GraphicsChoice::Software => true,
        GraphicsChoice::Auto => !probe.is_some_and(adequate),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(version: &str, renderer: &str) -> GlInfo {
        GlInfo {
            version: version.into(),
            renderer: renderer.into(),
            vendor: String::new(),
        }
    }

    #[test]
    fn versions() {
        assert_eq!(parse_gl_version("4.6.0 NVIDIA 551.23"), Some((4, 6)));
        assert_eq!(parse_gl_version("2.1 Mesa 23.0"), Some((2, 1)));
        assert_eq!(parse_gl_version("1.1.0"), Some((1, 1)));
        assert_eq!(parse_gl_version("3"), Some((3, 0)));
        assert_eq!(parse_gl_version(""), None);
        assert_eq!(parse_gl_version("x.y"), None);
    }

    #[test]
    fn adequacy() {
        assert!(adequate(&info("4.6.0 NVIDIA", "GeForce GTX 1060")));
        assert!(adequate(&info("2.1.0", "Intel")));
        assert!(!adequate(&info("2.0.0", "Intel")));
        assert!(!adequate(&info("1.1.0", "GDI Generic")));
        assert!(!adequate(&info("4.5", "GDI Generic")));
    }

    #[test]
    fn decision() {
        let good = info("4.6", "GPU");
        let bad = info("1.1.0", "GDI Generic");
        use GraphicsChoice::*;
        assert!(!use_software(Auto, true, Some(&good)));
        assert!(use_software(Auto, true, Some(&bad)));
        assert!(use_software(Auto, true, None));
        assert!(use_software(Software, true, Some(&good)));
        assert!(!use_software(Software, false, Some(&bad)));
        assert_eq!(GraphicsChoice::parse(" Software\n"), Some(Software));
        assert_eq!(Auto.toggled(), Software);
        assert_eq!(GraphicsChoice::parse(Auto.as_str()), Some(Auto));
    }
}
