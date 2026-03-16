// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
//
// Minimal Cadence UART driver for ZynqMP R5 — bare-metal, QEMU-verified.
//
// Register map (ZynqMP TRM §19.3 / QEMU hw/char/cadence_uart.c):
//   0x00  CR      Control Register
//   0x04  MR      Mode Register
//   0x08  IER     Interrupt Enable  (write 1 to set IMR bit)
//   0x0C  IDR     Interrupt Disable (write 1 to clear IMR bit)
//   0x10  IMR     Interrupt Mask    (read-only, = accumulated IER - IDR)
//   0x14  CISR    Channel Interrupt Status (write 1 to clear)
//   0x18  BAUDGEN Baud Rate Generator (CD)
//   0x1C  RXTOUT  RX Timeout counter
//   0x20  RXWM    RX FIFO trigger level (RTRIG)  ← reset default = 32!
//   0x2C  SR      Status Register (read-only)
//   0x30  FIFO    TX/RX data register
//   0x34  BAUDDIV Baud Rate Divider (BDIV)
//
// UART0 base: 0xFF00_0000
//
// QEMU reset defaults that matter:
//   CR    = 0x128  → TX_EN | RX_DIS | TXRST  (RX is DISABLED after reset!)
//   IMR   = 0x000  → all interrupts masked
//   RXWM  = 0x020  → trigger level = 32, but FIFO is only 16 deep → RTRIG never fires!
//
// Therefore enable_rx_interrupt() MUST:
//   1. Set RXWM = 1  (trigger on first byte)
//   2. Write IER with desired bits

const UART0_BASE: usize = 0xFF00_0000;

// ── CR bits ───────────────────────────────────────────────────────────────────
const CR_RXRST:  u32 = 1 << 0;   // RX FIFO + logic reset
const CR_TXRST:  u32 = 1 << 1;   // TX FIFO + logic reset
const CR_RX_EN:  u32 = 1 << 2;   // RX enable
const CR_RX_DIS: u32 = 1 << 3;   // RX disable
const CR_TX_EN:  u32 = 1 << 4;   // TX enable
const CR_TX_DIS: u32 = 1 << 5;   // TX disable

// ── SR bits (Status Register, read-only) ─────────────────────────────────────
const SR_RXEMPTY: u32 = 1 << 1;  // RX FIFO empty
const SR_TXFULL:  u32 = 1 << 4;  // TX FIFO full
const SR_TXEMPTY: u32 = 1 << 3;  // TX FIFO empty

// ── CISR / IER / IDR bits (Interrupt Status / Enable / Disable) ──────────────
// These bits are shared across CISR, IER, IDR, IMR.
pub const INT_RTRIG:  u32 = 1 << 0;  // RX FIFO reached trigger level (RXWM)
#[allow(dead_code)]
const INT_REMPTY: u32 = 1 << 1;  // RX FIFO became empty
pub const INT_TOUT:   u32 = 1 << 8;  // RX timeout (4 char-times of inactivity)

// All RX-related interrupt sources we care about.
// TOUT is important on QEMU because RXWM=1 fires RTRIG immediately, but
// partial reads leave bytes that only drain via timeout if the FIFO doesn't
// reach the trigger again.
pub const INT_RX_ALL: u32 = INT_RTRIG | INT_TOUT;

// ── Register offsets ─────────────────────────────────────────────────────────
const OFF_CR:      usize = 0x00;
const OFF_MR:      usize = 0x04;
const OFF_IER:     usize = 0x08;
const OFF_IDR:     usize = 0x0C;
const OFF_IMR:     usize = 0x10;
const OFF_CISR:    usize = 0x14;
const OFF_BAUDGEN: usize = 0x18;
const OFF_RXWM:    usize = 0x20;  // RX FIFO trigger level (called RTRIG in QEMU source)
const OFF_SR:      usize = 0x2C;
const OFF_FIFO:    usize = 0x30;
const OFF_BAUDDIV: usize = 0x34;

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

// ── Public API ────────────────────────────────────────────────────────────────

/// Initialise UART0 for TX + RX, 8N1.
///
/// After this call TX is usable for `putc`/`puts`.
/// RX is enabled but interrupts are NOT yet armed — call `enable_rx_interrupt()`
/// separately, after GIC has been initialised, to avoid spurious IRQs.
pub fn init() {
    let r = Regs::new(UART0_BASE);
    unsafe {
        // 1. Reset TX + RX FIFOs, disable TX + RX during reset
        r.write(OFF_CR, CR_TXRST | CR_RXRST | CR_TX_DIS | CR_RX_DIS);

        // 2. Mode: normal, 8-bit, 1-stop, no-parity
        //    MR[8:0] = 0b0_00_001_00_0  →  normal mode, 8-bit, no-parity, 1-stop
        r.write(OFF_MR, 0x0020);

        // 3. Baud rate (QEMU ignores these; write for real-HW compatibility)
        //    100 MHz ref / (CD * (BDIV+1)) = 100M / (62 * 7) ≈ 230769 baud
        r.write(OFF_BAUDGEN, 62);  // CD
        r.write(OFF_BAUDDIV, 6);   // BDIV

        // 4. Disable all UART interrupts (belt-and-suspenders before GIC init)
        r.write(OFF_IDR, 0xFFFF_FFFF);

        // 5. Enable TX + RX
        r.write(OFF_CR, CR_TX_EN | CR_RX_EN);
    }
}

/// Enable UART0 RX interrupts at the UART peripheral level.
///
/// Call AFTER `gic::init()` and `gic::enable_interrupt(intid::UART0)` but
/// BEFORE `support::enable_irq()`.
///
/// This function:
///   1. Sets RXWM = 1 so the first arriving byte triggers RTRIG.
///   2. Writes IER to unmask RTRIG + TOUT.
///   3. Clears any stale CISR bits.
pub fn enable_rx_interrupt() {
    let r = Regs::new(UART0_BASE);
    unsafe {
        // QEMU reset sets RXWM = 32 (>= FIFO depth of 16) → RTRIG never fires.
        // Set to 1 so a single received byte is enough to trigger.
        r.write(OFF_RXWM, 1);

        // Clear any stale interrupt status before arming
        r.write(OFF_CISR, 0xFFFF_FFFF);

        // Enable RX trigger + timeout interrupt sources
        r.write(OFF_IER, INT_RX_ALL);
    }
}

/// Disable all UART RX interrupts (writes IDR).
pub fn disable_rx_interrupt() {
    let r = Regs::new(UART0_BASE);
    unsafe {
        r.write(OFF_IDR, INT_RX_ALL);
    }
}

/// Returns the raw CISR value masked by IMR (i.e. active + unmasked interrupts).
///
/// Call from the IRQ handler to determine which UART event fired.
/// Does NOT clear any bits — call `clear_interrupt()` after servicing.
pub fn pending_interrupts() -> u32 {
    let r = Regs::new(UART0_BASE);
    unsafe {
        // CISR holds raw status; IMR holds enabled mask.
        // Active = CISR & IMR.
        let cisr = r.read(OFF_CISR);
        let imr  = r.read(OFF_IMR);
        cisr & imr
    }
}

/// Clear the specified CISR bits (write-1-to-clear).
///
/// Call after you have drained the RX FIFO and before returning from the
/// IRQ handler (before `gic::complete()`).
pub fn clear_interrupt(bits: u32) {
    let r = Regs::new(UART0_BASE);
    unsafe {
        r.write(OFF_CISR, bits);
    }
}

/// Read one byte from the RX FIFO.
/// Returns `None` if the FIFO is empty.
pub fn getc() -> Option<u8> {
    let r = Regs::new(UART0_BASE);
    unsafe {
        if r.read(OFF_SR) & SR_RXEMPTY != 0 {
            None
        } else {
            Some((r.read(OFF_FIFO) & 0xFF) as u8)
        }
    }
}

/// Write one byte, blocking while TX FIFO is full.
pub fn putc(byte: u8) {
    let r = Regs::new(UART0_BASE);
    unsafe {
        while r.read(OFF_SR) & SR_TXFULL != 0 {}
        r.write(OFF_FIFO, byte as u32);
    }
}

/// Write a string slice (converts '\n' → '\r\n').
pub fn puts(s: &str) {
    for b in s.bytes() {
        if b == b'\n' { putc(b'\r'); }
        putc(b);
    }
}

/// Print a u32 in decimal (no alloc, no format!).
pub fn put_u32(mut n: u32) {
    if n == 0 { putc(b'0'); return; }
    let mut buf = [0u8; 10];
    let mut i = 10usize;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    for &b in &buf[i..] { putc(b); }
}

/// Print a u32 as zero-padded hex: "0xABCD_1234".
pub fn put_hex(n: u32) {
    puts("0x");
    for i in (0..8).rev() {
        let nib = (n >> (i * 4)) & 0xF;
        let c = if nib < 10 { b'0' + nib as u8 } else { b'A' + nib as u8 - 10 };
        putc(c);
        if i == 4 { putc(b'_'); }
    }
}

/// Wait until TX FIFO is fully drained.
pub fn flush() {
    let r = Regs::new(UART0_BASE);
    unsafe {
        while r.read(OFF_SR) & SR_TXEMPTY == 0 {}
    }
}
