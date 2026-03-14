// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
#![no_std]
#![no_main]

use cortex_r5::support;
use zynqmp_r5::uart;

#[no_mangle]
pub extern "C" fn _start() -> ! {
    uart::init();
    uart::puts("Tock OS — ZynqMP R5_0 (QEMU)\n");
    uart::puts("arch: ARMv7-R Cortex-R5F\n");
    uart::flush();

    support::enable_irq();
    loop {
        support::wfi();
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    uart::puts("\n*** PANIC");
    if let Some(loc) = info.location() {
        uart::puts(" at ");
        uart::puts(loc.file());
        // print line number manually (no format! in no_std without alloc)
        uart::puts(":");
        print_u32(loc.line());
    }
    uart::puts(" ***\n");
    uart::flush();
    loop {
        support::wfi();
    }
}

/// Print a u32 decimal without alloc/format.
fn print_u32(mut n: u32) {
    if n == 0 {
        uart::putc(b'0');
        return;
    }
    let mut buf = [0u8; 10];
    let mut i = 10usize;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    for &b in &buf[i..] {
        uart::putc(b);
    }
}
