//! Embeds the icon, the application manifest and the version resource into
//! fruitcraft-setup.exe when building for Windows with a GNU toolchain (windres).
use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=res/app.rc");
    println!("cargo:rerun-if-changed=res/app.manifest");
    println!("cargo:rerun-if-changed=../../launcher/windows/res/fruitcraft.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let res_dir = manifest_dir.join("res");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("app_res.o");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env != "gnu" {
        println!("cargo:warning=resources are only embedded for the *-windows-gnu targets");
        return;
    }

    let candidates: Vec<String> = match env::var("WINDRES") {
        Ok(w) => vec![w],
        Err(_) => vec!["x86_64-w64-mingw32-windres".into(), "windres".into()],
    };
    for windres in &candidates {
        let status = Command::new(windres)
            .current_dir(&res_dir)
            .args(["--input", "app.rc", "--output-format=coff", "--output"])
            .arg(&out)
            .status();
        match status {
            Ok(s) if s.success() => {
                println!("cargo:rustc-link-arg-bins={}", out.display());
                return;
            }
            Ok(s) => panic!("{windres} failed with {s}"),
            Err(_) => continue,
        }
    }
    println!(
        "cargo:warning=windres not found: fruitcraft-setup.exe is built without icon/manifest"
    );
}
