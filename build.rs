use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/rustytube.rc");
    println!("cargo:rerun-if-changed=assets/rustytube.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_path = out_dir.join("rustytube.res");
    let rc_path = PathBuf::from("assets/rustytube.rc");

    let compiled = Command::new("rc.exe")
        .args(["/fo", &res_path.to_string_lossy(), &rc_path.to_string_lossy()])
        .status()
        .is_ok_and(|s| s.success())
        || Command::new("llvm-rc")
            .args(["/FO", &res_path.to_string_lossy(), &rc_path.to_string_lossy()])
            .status()
            .is_ok_and(|s| s.success())
        || Command::new("x86_64-w64-mingw32-windres")
            .args([
                &rc_path.to_string_lossy(),
                "-O",
                "coff",
                "-o",
                &res_path.to_string_lossy(),
            ])
            .status()
            .is_ok_and(|s| s.success());

    if compiled {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    } else {
        println!("cargo:warning=Could not compile Windows icon resource (rc.exe/llvm-rc/windres not found)");
    }
}
