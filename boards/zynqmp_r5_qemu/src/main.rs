// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
//
// ZynqMP R5_0 QEMU — bare-metal GIC + UART interrupt validation.
//
// Boot sequence:
//   _reset_handler (vectors.s)
//     → _start (here)
//         uart::init()
//         GIC.init()
//         GIC.enable_interrupt(UART0=53)
//         uart::enable_rx_interrupt()   ← arms UART IER + sets RXWM=1
//         cpsie i
//         loop { wfi }
//
// When a character is typed in the QEMU console:
//   CPU → IRQ exception → _irq_handler (vectors.s, sub lr,lr,#4 corrected)
//     → r5_irq_handler (here)
//         GIC.next_pending() → Some(53)
//         handle_uart0_irq() → drain FIFO, print, clear CISR
//         GIC.complete(53)
//
// Expected output after typing 'A':
//   [IRQ] UART0 rx=0x00000041 'A'

#![no_std]
#![no_main]

use cortex_r5::support;
use zynqmp_r5::gic::{self, Gic, GICD_BASE, GICC_BASE};
use zynqmp_r5::uart;

// ── Static GIC instance ───────────────────────────────────────────────────────
//
// Gic::new() and GICD_BASE / GICC_BASE are all const, so this is a true
// compile-time constant — no runtime initialisation needed.
//
// Safety: single-core bare-metal, no preemption. We only call mutable methods
// (init, enable_interrupt) before enabling IRQs, so there is no concurrent
// access to the MMIO registers.
static GIC: Gic = Gic::new(GICD_BASE, GICC_BASE);

// ── Entry point ───────────────────────────────────────────────────────────────

#[no_mangle]
pub extern "C" fn _start() -> ! {
    // 1. UART for debug output (TX-only until interrupt is armed)
    uart::init();
    uart::puts("\n=== Tock OS — ZynqMP R5_0 (QEMU) ===\n");
    uart::puts("arch: ARMv7-R Cortex-R5F\n");
    uart::flush();

    // 2. Initialise GIC (Distributor + CPU Interface)
    //    Must happen before enable_interrupt() and before cpsie i.
    uart::puts("[boot] GIC init...\n");
    GIC.init();
    uart::puts("[boot] GIC init OK\n");

    // 3. Enable UART0 interrupt at the Distributor (SPI #21, intid 53)
    GIC.enable_interrupt(gic::intid::UART0);
    uart::puts("[boot] GIC: UART0 intid=53 enabled\n");

    // 4. Enable UART RX interrupt at the peripheral (IER + RXWM)
    //    Sets RXWM=1: first received byte fires RTRIG immediately.
    //    Also arms TOUT: fires 4 char-times after the last received byte.
    uart::enable_rx_interrupt();
    uart::puts("[boot] UART RX interrupt armed (RXWM=1, IER=RTRIG|TOUT)\n");

    // 5. Unmask CPU IRQ.
    //    From this point any GIC-forwarded IRQ will invoke r5_irq_handler.
    uart::puts("[boot] Enabling IRQ — type a character to test\n");
    support::enable_irq();
    uart::flush();

    // 6. Idle — WFI wakes on IRQ, r5_irq_handler runs, then we loop back.
    loop {
        support::wfi();
    }
}

// ── IRQ handler ───────────────────────────────────────────────────────────────
//
// Overrides the weak `r5_irq_handler` stub in arch/cortex-r5/src/vectors.s.
// Called by _irq_handler (vectors.s) with ExceptionFrame* in r0 (unused here).
//
// Design mirrors the RISC-V PLIC claim/complete loop in Tock's existing ports:
//   next_pending()  → acknowledge  (Pending → Active in GIC state machine)
//   <service>
//   complete(intid) → end-of-interrupt (Active → Inactive)
//
// This will be lifted verbatim into chips/zynqmp_r5/src/chip.rs when we
// integrate the Tock Chip trait later.

#[no_mangle]
pub extern "C" fn r5_irq_handler(_frame: *const cortex_r5::support::ExceptionFrame) {
    loop {
        let intid = match GIC.next_pending() {
            Some(id) => id,
            None => break,
        };

        match intid {
            gic::intid::UART0 => handle_uart0_irq(),
            other => {
                uart::puts("[IRQ] unhandled intid=");
                uart::put_u32(other);
                uart::puts("\n");
            }
        }

        GIC.complete(intid);
    }
}

// ── UART0 interrupt service routine ──────────────────────────────────────────

fn handle_uart0_irq() {
    // Which UART event(s) fired? (CISR & IMR)
    let pending = uart::pending_interrupts();

    // Drain the RX FIFO regardless of whether it was RTRIG or TOUT.
    if pending & (uart::INT_RTRIG | uart::INT_TOUT) != 0 {
        while let Some(byte) = uart::getc() {
            uart::puts("[IRQ] UART0 rx=");
            uart::put_hex(byte as u32);
            uart::puts(" '");
            if byte >= 0x20 && byte < 0x7F {
                uart::putc(byte);     // printable ASCII — echo as-is
            } else {
                uart::putc(b'.');     // control / non-ASCII — show placeholder
            }
            uart::puts("'\n");
        }
    }

    // Clear serviced CISR bits (write-1-to-clear) BEFORE GIC.complete().
    // If we cleared after complete(), the UART could re-assert the IRQ line
    // between the two writes and cause a spurious re-entry.
    uart::clear_interrupt(pending);
}

// ── Panic handler ─────────────────────────────────────────────────────────────

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    support::disable_interrupts();
    uart::puts("\n\n*** PANIC");
    if let Some(loc) = info.location() {
        uart::puts(" at ");
        uart::puts(loc.file());
        uart::puts(":");
        uart::put_u32(loc.line());
    }
    uart::puts(" ***\n");
    uart::flush();
    loop {
        support::wfi();
    }
}
