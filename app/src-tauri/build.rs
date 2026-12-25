fn main() {
    // Whisper's Metal backend uses Clang's platform availability checks.
    // Rust links with -nodefaultlibs, so supply the matching Apple runtime.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let output = std::process::Command::new("xcrun")
            .args(["--sdk", "macosx", "clang", "-print-file-name=libclang_rt.osx.a"])
            .output()
            .expect("locate the macOS Clang runtime");
        let path = std::str::from_utf8(&output.stdout).unwrap().trim();
        assert!(output.status.success() && std::path::Path::new(path).is_file(), "macOS Clang runtime missing: {path}");
        println!("cargo:rustc-link-arg={path}");
    }
    tauri_build::build()
}
