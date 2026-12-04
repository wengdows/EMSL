use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=resources/app.rc");
    println!("cargo:rerun-if-changed=resources/app.ico");

    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let res_dir = manifest.join("resources");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("app.res.o");

    // 宿主为 Windows 时使用 windres；交叉编译使用 mingw 前缀版本
    let candidates = if cfg!(target_os = "windows") {
        vec!["windres"]
    } else {
        vec![
            "x86_64-w64-mingw32-windres",
            "windres",
        ]
    };

    for tool in candidates {
        let status = Command::new(tool)
            .current_dir(&res_dir)
            .arg("app.rc")
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&out)
            .status();
        if let Ok(s) = status {
            if s.success() {
                println!("cargo:rustc-link-arg-bins={}", out.display());
                return;
            }
        }
    }
    println!("cargo:warning=windres unavailable; icon/version info not embedded");
}
