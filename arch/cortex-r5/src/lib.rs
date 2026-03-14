// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
//
// ARMv7-R (Cortex-R5) architecture crate for Tock OS.
//
// Assembly (vector table, reset handler, exception stubs) lives in
// src/vectors.s and is compiled by build.rs via command using
// arm-none-eabi-gcc.  This avoids LLVM integrated assembler limitations
// on the armv7r-none-eabihf target (defaults to Thumb2, no .arm directive).

#![no_std]

pub mod support;
pub use support::ExceptionFrame;
