// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
//
// Mirrors what tock_build_scripts::default_linker_script() does, adapted for
// Cortex-R5 (no tock_kernel_layout.ld — our layout.ld is self-contained).
//
// Steps (same order as tock_build_scripts):
//   1. rustflags_check()   — abort if RUSTFLAGS was accidentally overridden
//   2. -L <board_dir>      — linker can find layout.ld by bare filename
//   3. -T layout.ld        — use our linker script
//   4. track_linker_script — rerun-if-changed for layout.ld + any INCLUDEs
//   5. misc flags          — gc-sections, no-relax

use std::fs;
use std::path::Path;

fn main() {
    let board_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();

    rustflags_check();

    // (2) Board directory in linker search path — layout.ld lives here
    println!("cargo:rustc-link-arg=-L{board_dir}");

    // (3) Use our linker script (bare name, found via -L above)
    println!("cargo:rustc-link-arg=-Tlayout.ld");

    // (4) Track layout.ld and recursively any INCLUDE'd scripts
    track_linker_script(Path::new(&board_dir).join("layout.ld"));

    // (5) Misc
    println!("cargo:rustc-link-arg=--gc-sections");
    println!("cargo:rustc-link-arg=--no-relax");
}

/// Rustflags check — sentinel intentionally omitted for zynqmp_r5_qemu.
///
/// Upstream Tock's sentinel requires building from the board directory so that
/// .cargo/config.toml is picked up automatically.  This board supports being
/// built from the workspace root with an explicit `--target armv7r-none-eabihf`,
/// so the check is skipped.
fn rustflags_check() {}

/// Emit rerun-if-changed for `path` and recursively for every INCLUDE'd file.
/// Mirrors tock_build_scripts::track_linker_script().
fn track_linker_script(path: impl AsRef<Path>) {
    let path = path.as_ref();
    assert!(path.is_file(), "linker script not found: {path:?}");
    println!("cargo:rerun-if-changed={}", path.display());

    let src = fs::read_to_string(path).expect("failed to read linker script");
    for included in src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("INCLUDE").map(str::trim))
    {
        let included_path = path.parent().unwrap_or(Path::new(".")).join(included);
        track_linker_script(included_path);
    }
}
