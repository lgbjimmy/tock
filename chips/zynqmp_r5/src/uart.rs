// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
//
// Minimal Cadence UART driver for ZynqMP R5 — enough to print via QEMU.
//
// Register map (ZynqMP TRM §19.3):
//   0x00  CR      Control Register
//   0x04  MR      Mode Register
//   0x08  IER     Interrupt Enable
//   0x0C  IDR     Interrupt Disable
//   0x10  IMR     Interrupt Mask
//   0x14  ISR     Interrupt Status
//   0x18  BAUDGEN Baud Rate Generator
//   0x2C  SR      Status Register
//   0x30  FIFO    TX/RX FIFO
//   0x34  BAUDDIV Baud Rate Divider
//
// UART0 base: 0xFF00_0000  (connected to QEMU's serial output)

const UART0_BASE: usize = 0xFF00_0000;

// Status Register bits
const SR_TXFULL:  u32 = 1 << 4;   // TX FIFO full
const SR_TXEMPTY: u32 = 1 << 3;   // TX FIFO empty

// Control Register bits
const CR_TX_EN:   u32 = 1 << 4;   // TX enable
const CR_RX_EN:   u32 = 1 << 2;   // RX enable
const CR_TXRST:   u32 = 1 << 1;   // TX reset
const CR_RXRST:   u32 = 1 << 0;   // RX reset

struct Regs(*mut u32);

impl Regs {
    fn new(base: usize) -> Self { Regs(base as *mut u32) }

    unsafe fn read(&self, offset: usize) -> u32 {
        core::ptr::read_volatile(self.0.add(offset / 4))
    }
    unsafe fn write(&self, offset: usize, val: u32) {
        core::ptr::write_volatile(self.0.add(offset / 4), val)
    }
}

/// Initialise UART0 for 8N1 (baud rate set for real HW; QEMU ignores it).
///
/// QEMU's Cadence UART model mostly ignores baud settings, but we write
/// them anyway so the same code works on real hardware.
///
/// Input ref clock assumed: 100 MHz (QEMU default IOP clock).
///   BAUDGEN = 62  (CD)
///   BAUDDIV = 6   (BDIV)
///   Baud = 100_000_000 / (62 * (6+1)) = ~230769  — QEMU ignores baud settings
pub fn init() {
    let r = Regs::new(UART0_BASE);
    unsafe {
        // 1. Reset TX + RX, disable everything
        r.write(0x00, CR_TXRST | CR_RXRST);

        // 2. Mode: normal, 8-bit, 1 stop, no parity
        r.write(0x04, 0x0020);  // CHMODE=normal, CHRL=8bit, NBSTOP=1, PAR=none

        // 3. Baud rate
        r.write(0x18, 62);      // BAUDGEN (CD)
        r.write(0x34, 6);       // BAUDDIV (BDIV)

        // 4. Enable TX + RX
        r.write(0x00, CR_TX_EN | CR_RX_EN);
    }
}

/// Write a single byte, blocking until the TX FIFO has space.
pub fn putc(byte: u8) {
    let r = Regs::new(UART0_BASE);
    unsafe {
        // Spin while TX FIFO is full
        while r.read(0x2C) & SR_TXFULL != 0 {}
        r.write(0x30, byte as u32);
    }
}

/// Write a string slice.
pub fn puts(s: &str) {
    for b in s.bytes() {
        if b == b'\n' {
            putc(b'\r');
        }
        putc(b);
    }
}

/// Flush: wait until TX FIFO is empty.
pub fn flush() {
    let r = Regs::new(UART0_BASE);
    unsafe {
        while r.read(0x2C) & SR_TXEMPTY == 0 {}
    }
}
