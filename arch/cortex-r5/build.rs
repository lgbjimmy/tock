// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
//
// Compiles src/vectors.s directly with arm-none-eabi-as (GNU assembler),
// bypassing the LLVM integrated assembler and the cc crate's host detection.

use std::path::Path;
use std::process::Command;

fn main() {
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let fpu = std::env::var("CARGO_FEATURE_FPU").is_ok();

    let obj = Path::new(&out_dir).join("vectors.o");
    let lib = Path::new(&out_dir).join("libvectors.a");

    // Assemble vectors.s with arm-none-eabi-gcc -x assembler-with-cpp
    // so that #ifdef FPU_ENABLED in the .s file is handled by cpp.
    let mut cmd = Command::new("arm-none-eabi-gcc");
    cmd.args([
        "-x", "assembler-with-cpp",
        "-mcpu=cortex-r5",
        "-mfpu=vfpv3-d16",
        "-mfloat-abi=hard",
        "-marm",
        "-c",
        "src/vectors.s",
        "-o", obj.to_str().unwrap(),
    ]);
    if fpu {
        cmd.arg("-DFPU_ENABLED");
    }

    let status = cmd.status().expect("failed to run arm-none-eabi-gcc");
    assert!(status.success(), "arm-none-eabi-gcc failed");

    // Archive the object into a static lib so Cargo can link it.
    let status = Command::new("arm-none-eabi-ar")
        .args(["crs", lib.to_str().unwrap(), obj.to_str().unwrap()])
        .status()
        .expect("failed to run arm-none-eabi-ar");
    assert!(status.success(), "arm-none-eabi-ar failed");

    // Tell Cargo where to find the lib and what to link.
    println!("cargo:rustc-link-search=native={out_dir}");
    println!("cargo:rustc-link-lib=static=vectors");
    println!("cargo:rerun-if-changed=src/vectors.s");
}
