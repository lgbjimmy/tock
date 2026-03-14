// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

/// Context frame saved by each exception stub onto the exception-mode stack.
///
/// Stack layout (lowest address first, sp points to spsr):
///   [sp+0]   SPSR
///   [sp+4]   r0
///   ...
///   [sp+52]  r12
///   [sp+56]  LR  (pre-adjusted to the true faulting PC)
#[repr(C)]
pub struct ExceptionFrame {
    pub spsr: u32,
    pub r0:  u32, pub r1:  u32, pub r2:  u32, pub r3:  u32,
    pub r4:  u32, pub r5:  u32, pub r6:  u32, pub r7:  u32,
    pub r8:  u32, pub r9:  u32, pub r10: u32, pub r11: u32,
    pub r12: u32,
    pub lr:  u32,   // true faulting / interrupted PC
}

// ─── Default Rust exception handlers ─────────────────────────────────────────
// These are the targets called by the assembly stubs in lib.rs.
// Marked #[no_mangle] so the symbol names are stable.
//
// The chip crate overrides whichever handlers it needs by defining a
// non-weak function with the same name (e.g. r5_irq_handler in zynqmp_r5).

#[no_mangle]
pub extern "C" fn r5_undefined_instruction_handler(frame: *const ExceptionFrame) {
    let f = unsafe { &*frame };
    panic!("Undefined Instruction  PC={:#010x}  SPSR={:#010x}", f.lr, f.spsr);
}

/// Tock syscall gateway — override in chip/board crate.
#[no_mangle]
pub extern "C" fn r5_svc_handler(_frame: *const ExceptionFrame) {}

#[no_mangle]
pub extern "C" fn r5_prefetch_abort_handler(
    frame: *const ExceptionFrame,
    ifsr: u32,
    ifar: u32,
) {
    let f = unsafe { &*frame };
    panic!(
        "Prefetch Abort  PC={:#010x}  IFSR={:#010x}  IFAR={:#010x}  SPSR={:#010x}",
        f.lr, ifsr, ifar, f.spsr
    );
}

#[no_mangle]
pub extern "C" fn r5_data_abort_handler(
    frame: *const ExceptionFrame,
    dfsr: u32,
    dfar: u32,
) {
    let f = unsafe { &*frame };
    panic!(
        "Data Abort  PC={:#010x}  DFSR={:#010x}  DFAR={:#010x}  SPSR={:#010x}",
        f.lr, dfsr, dfar, f.spsr
    );
}

/// Override in chip crate to read GIC IAR and dispatch.
#[no_mangle]
pub extern "C" fn r5_irq_handler(_frame: *const ExceptionFrame) {}

#[no_mangle]
pub extern "C" fn r5_fiq_handler(_frame: *const ExceptionFrame) {
    panic!("Unhandled FIQ");
}

// ─── Inline CP15 / CPSR helpers ───────────────────────────────────────────────

/// Disable both IRQ and FIQ (CPSID IF).
#[inline(always)]
pub fn disable_interrupts() {
    unsafe { core::arch::asm!("cpsid if", options(nostack, preserves_flags)) };
}

/// Enable IRQ (CPSIE I). Does not touch FIQ mask.
#[inline(always)]
pub fn enable_irq() {
    unsafe { 
       core::arch::asm!(
            ".arm", 
            "cpsie i", 
            options(nostack, preserves_flags)
        ) 
    };
}

/// DSB + ISB (full memory + instruction barrier).
#[inline(always)]
pub fn dsb_isb() {
    unsafe { core::arch::asm!("dsb sy", "isb sy", options(nostack, preserves_flags)) };
}

/// Wait for Interrupt — low-power idle.
#[inline(always)]
pub fn wfi() {
    unsafe { core::arch::asm!("wfi", options(nostack, preserves_flags)) };
}

/// Read CPSR.
#[inline(always)]
pub fn cpsr() -> u32 {
    let v: u32;
    unsafe { core::arch::asm!("mrs {0}, cpsr", out(reg) v) };
    v
}

/// Read MIDR — identifies CPU part / revision.
#[inline(always)]
pub fn midr() -> u32 {
    let v: u32;
    unsafe { core::arch::asm!("mrc p15, 0, {0}, c0, c0, 0", out(reg) v) };
    v
}
