// SPDX-License-Identifier: GPL-3.0-only
use std::path::Path;

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let vendor = Path::new(&manifest_dir).join("../../vendor/eigenmath");
    for file in ["eigenmath.c", "port.c", "port.h"] {
        println!("cargo:rerun-if-changed={}", vendor.join(file).display());
    }
    cc::Build::new()
        .files([vendor.join("eigenmath.c"), vendor.join("port.c")])
        .include(&vendor)
        // The M7 has a double-precision FPU, and Eigenmath computes in doubles.
        .flag("-mcpu=cortex-m7")
        .flag("-mfpu=fpv5-d16")
        .flag("-mfloat-abi=hard")
        .flag("-ffreestanding")
        .flag("-ffunction-sections")
        .flag("-fdata-sections")
        .opt_level_str("s")
        .warnings(false)
        .compile("eigenmath");
}
