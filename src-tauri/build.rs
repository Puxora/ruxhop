use std::{env, fs, path::PathBuf};

fn main() {
    if matches!(
        env::var("CARGO_CFG_TARGET_OS").as_deref(),
        Ok("windows" | "macos")
    ) {
        let version = env!("CARGO_PKG_VERSION");
        let target = env::var("TARGET").unwrap();
        let file = PathBuf::from("../target/desktop-cli").join(format!("{version}-{target}"));
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("cli.bin");
        println!("cargo:rerun-if-changed={}", file.display());
        if file.is_file() {
            fs::copy(file, out).expect("embed ruxhop-cli");
        } else {
            // Development and cargo test do not require a release binary.
            fs::write(out, []).unwrap();
        }
    }
    tauri_build::build();
}
