fn main() {
    // Runtime packages may only install the versioned libmpv SONAME.
    #[cfg(target_os = "linux")]
    if std::env::var("HOST") == std::env::var("TARGET") {
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let target = out.join("libmpv.so");
        if let Ok(result) = std::process::Command::new("cc")
            .arg("-print-file-name=libmpv.so.2")
            .output()
        {
            let path = std::path::PathBuf::from(String::from_utf8_lossy(&result.stdout).trim());
            if path.is_absolute() && path.exists() {
                if !target.exists() {
                    std::os::unix::fs::symlink(path, target).expect("link libmpv runtime");
                }
                println!("cargo:rustc-link-search=native={}", out.display());
            }
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
