//! The MinGW bundled with Rust's `windows-gnu` toolchain has no `libimm32.a`,
//! which miniquad links for IME support. The `winapi` crate (already a
//! dependency) ships the same import library as `libwinapi_imm32.a`, so we
//! provide a `libimm32.a` that is a GNU ld linker script redirecting to it.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let var = |k: &str| env::var(k).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "gnu" {
        return;
    }
    let out = PathBuf::from(var("OUT_DIR"));
    fs::write(out.join("libimm32.a"), "INPUT(-lwinapi_imm32)\n").expect("write libimm32.a");
    println!("cargo:rustc-link-search=native={}", out.display());
}
