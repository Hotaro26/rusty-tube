use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/rustytube.rc");
    println!("cargo:rerun-if-changed=assets/rustytube.ico");
    println!("cargo:rerun-if-changed=src/auth/macos_login.m");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        compile_macos_login_helper();
        return;
    }

    if target_os != "windows" {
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

fn compile_macos_login_helper() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let obj_path = out_dir.join("macos_login.o");
    let lib_path = out_dir.join("libmacos_login.a");

    let mut clang = Command::new("clang");
    clang.args([
        "-fobjc-arc",
        "-O2",
        "-Wall",
        "-Wextra",
        "-c",
        "src/auth/macos_login.m",
        "-o",
    ]);
    clang.arg(&obj_path);

    if let Some(arch) = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => Some("arm64"),
        Ok("x86_64") => Some("x86_64"),
        _ => None,
    } {
        clang.args(["-arch", arch]);
    }

    if let Ok(target_ver) = env::var("MACOSX_DEPLOYMENT_TARGET") {
        if !target_ver.trim().is_empty() {
            clang.arg(format!("-mmacosx-version-min={}", target_ver.trim()));
        }
    }

    if env::var_os("SDKROOT").is_none() {
        if let Ok(out) = Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
        {
            if out.status.success() {
                let sdk = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !sdk.is_empty() {
                    clang.args(["-isysroot", &sdk]);
                }
            }
        }
    }

    let status = clang
        .status()
        .expect("Failed to execute clang for src/auth/macos_login.m");
    assert!(status.success(), "clang failed compiling src/auth/macos_login.m");

    let ar_status = Command::new("ar")
        .args(["crs"])
        .arg(&lib_path)
        .arg(&obj_path)
        .status()
        .expect("Failed to execute ar for libmacos_login.a");
    assert!(ar_status.success(), "ar failed creating libmacos_login.a");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=macos_login");
    println!("cargo:rustc-link-lib=framework=WebKit");
    println!("cargo:rustc-link-lib=framework=Cocoa");
}
