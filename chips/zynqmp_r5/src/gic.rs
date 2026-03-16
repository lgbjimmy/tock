// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.
//
// GIC PL390 driver — Xilinx ZynqMP Cortex-R5
//
// Hardware addresses (ZynqMP TRM UG1085 §13):
//   GICD (Distributor)   0xF901_0000
//   GICC (CPU Interface) 0xF902_0000
//
// Interrupt ID layout:
//   0–15   SGI  Software Generated Interrupts (per-CPU)
//   16–31  PPI  Private Peripheral Interrupts (per-CPU)
//   32+    SPI  Shared Peripheral Interrupts
//
// Relevant ZynqMP SPIs (TRM Table 13-1):
//   UART0  SPI #21  → intid 53
//   UART1  SPI #22  → intid 54
//   TTC0_0 SPI #36  → intid 68

use kernel::utilities::registers::interfaces::{Readable, Writeable};
use kernel::utilities::registers::{register_bitfields, ReadOnly, ReadWrite};
use kernel::utilities::StaticRef;

// ── Register structs ──────────────────────────────────────────────────────────
//
// Plain #[repr(C)] with explicit _reserved fields.
// register_structs! macro is awkward for GICD because the gap between
// ICACTIVER (0x380) and IPRIORITYR (0x400) requires many placeholder entries.

/// GIC Distributor registers (GICD) — ARM IHI0048B §4.1
#[repr(C)]
pub struct GicdRegs {
    /// 0x000  Distributor Control Register
    pub ctlr:       ReadWrite<u32, GICD_CTLR::Register>,
    /// 0x004  Interrupt Controller Type Register
    pub typer:      ReadOnly<u32, GICD_TYPER::Register>,
    /// 0x008  Distributor Implementer ID
    pub iidr:       ReadOnly<u32>,
    _r0:            [u32; 29],          // 0x00C–0x07C
    /// 0x080  Interrupt Group Registers  [n] covers intids 32n..32n+31
    pub igroupr:    [ReadWrite<u32>; 4],  // intid 0–127
    _r1:            [u32; 28],          // 0x090–0x0FC
    /// 0x100  Interrupt Set-Enable Registers
    pub isenabler:  [ReadWrite<u32>; 4],
    _r2:            [u32; 28],          // 0x110–0x17C
    /// 0x180  Interrupt Clear-Enable Registers
    pub icenabler:  [ReadWrite<u32>; 4],
    _r3:            [u32; 28],          // 0x190–0x1FC
    /// 0x200  Interrupt Set-Pending Registers
    pub ispendr:    [ReadWrite<u32>; 4],
    _r4:            [u32; 28],          // 0x210–0x27C
    /// 0x280  Interrupt Clear-Pending Registers
    pub icpendr:    [ReadWrite<u32>; 4],
    _r5:            [u32; 28],          // 0x290–0x2FC
    /// 0x300  Interrupt Active Bit Registers
    pub isactiver:  [ReadWrite<u32>; 4],
    _r6:            [u32; 60],          // 0x310–0x3FC
    /// 0x400  Interrupt Priority Registers (1 byte per intid, 4 per word)
    pub ipriorityr: [ReadWrite<u32>; 32], // intid 0–127
    _r7:            [u32; 224],         // 0x480–0x7FC
    /// 0x800  Interrupt Processor Targets (1 byte per intid)
    ///        [0..7] are read-only (SGI/PPI); [8..] are writable (SPI)
    pub itargetsr:  [ReadWrite<u32>; 32], // intid 0–127
    _r8:            [u32; 224],         // 0x880–0xBFC
    /// 0xC00  Interrupt Configuration Registers (2 bits per intid)
    pub icfgr:      [ReadWrite<u32>; 8],  // intid 0–127
    _r9:            [u32; 56],          // 0xC20–0xCFC
    _r10:           [u32; 128],         // 0xD00–0xEFC
    /// 0xF00  Software Generated Interrupt Register (write-only)
    pub sgir:       ReadWrite<u32, GICD_SGIR::Register>,
}

// Compile-time offset checks — catch struct layout bugs immediately.
const _: () = assert!(core::mem::offset_of!(GicdRegs, ctlr)       == 0x000);
const _: () = assert!(core::mem::offset_of!(GicdRegs, isenabler)   == 0x100);
const _: () = assert!(core::mem::offset_of!(GicdRegs, icenabler)   == 0x180);
const _: () = assert!(core::mem::offset_of!(GicdRegs, ispendr)     == 0x200);
const _: () = assert!(core::mem::offset_of!(GicdRegs, icpendr)     == 0x280);
const _: () = assert!(core::mem::offset_of!(GicdRegs, isactiver)   == 0x300);
const _: () = assert!(core::mem::offset_of!(GicdRegs, ipriorityr)  == 0x400);
const _: () = assert!(core::mem::offset_of!(GicdRegs, itargetsr)   == 0x800);
const _: () = assert!(core::mem::offset_of!(GicdRegs, icfgr)       == 0xC00);
const _: () = assert!(core::mem::offset_of!(GicdRegs, sgir)        == 0xF00);

/// GIC CPU Interface registers (GICC) — ARM IHI0048B §4.1
#[repr(C)]
pub struct GiccRegs {
    /// 0x000  CPU Interface Control Register
    pub ctlr:  ReadWrite<u32, GICC_CTLR::Register>,
    /// 0x004  Interrupt Priority Mask Register
    pub pmr:   ReadWrite<u32, GICC_PMR::Register>,
    /// 0x008  Binary Point Register
    pub bpr:   ReadWrite<u32>,
    /// 0x00C  Interrupt Acknowledge Register — READ to acknowledge
    pub iar:   ReadOnly<u32, GICC_IAR::Register>,
    /// 0x010  End of Interrupt Register — WRITE to signal EOI
    pub eoir:  ReadWrite<u32, GICC_EOIR::Register>,
    /// 0x014  Running Priority Register
    pub rpr:   ReadOnly<u32>,
    /// 0x018  Highest Priority Pending Interrupt (read-only, no side-effect)
    pub hppir: ReadOnly<u32, GICC_IAR::Register>,
}

const _: () = assert!(core::mem::offset_of!(GiccRegs, ctlr)  == 0x000);
const _: () = assert!(core::mem::offset_of!(GiccRegs, pmr)   == 0x004);
const _: () = assert!(core::mem::offset_of!(GiccRegs, iar)   == 0x00C);
const _: () = assert!(core::mem::offset_of!(GiccRegs, eoir)  == 0x010);
const _: () = assert!(core::mem::offset_of!(GiccRegs, hppir) == 0x018);

// ── Bitfields ────────────────────────────────────────────────────────────────

register_bitfields![u32,
    GICD_CTLR [
        EnableGrp1 OFFSET(1) NUMBITS(1) [],
        EnableGrp0 OFFSET(0) NUMBITS(1) []
    ],
    GICD_TYPER [
        ITLinesNumber OFFSET(0) NUMBITS(5) []
    ],
    GICD_SGIR [
        TargetListFilter OFFSET(24) NUMBITS(2) [
            TargetList = 0b00,
            Others     = 0b01,
            MySelf     = 0b10
        ],
        CPUTargetList OFFSET(16) NUMBITS(8) [],
        SGIINTID      OFFSET(0)  NUMBITS(4) []
    ],
    GICC_CTLR [
        EnableGrp1 OFFSET(1) NUMBITS(1) [],
        EnableGrp0 OFFSET(0) NUMBITS(1) []
    ],
    GICC_PMR [
        Priority OFFSET(0) NUMBITS(8) []
    ],
    // Shared bitfield layout for IAR, EOIR, HPPIR
    GICC_IAR [
        CPUID OFFSET(10) NUMBITS(3) [],
        IntID OFFSET(0)  NUMBITS(10) []
    ],
    GICC_EOIR [
        CPUID OFFSET(10) NUMBITS(3) [],
        IntID OFFSET(0)  NUMBITS(10) []
    ]
];

// ── Hardware base addresses ───────────────────────────────────────────────────

pub const GICD_BASE: StaticRef<GicdRegs> =
    unsafe { StaticRef::new(0xF901_0000 as *const GicdRegs) };

pub const GICC_BASE: StaticRef<GiccRegs> =
    unsafe { StaticRef::new(0xF902_0000 as *const GiccRegs) };

// ── Known ZynqMP interrupt IDs ────────────────────────────────────────────────

pub mod intid {
    pub const UART0:  u32 = 53;  // SPI #21
    pub const UART1:  u32 = 54;  // SPI #22
    pub const TTC0_0: u32 = 68;  // SPI #36
    pub const TTC0_1: u32 = 69;  // SPI #37
    pub const TTC0_2: u32 = 70;  // SPI #38
}

/// GICC_IAR value that indicates no real interrupt is pending.
pub const SPURIOUS: u32 = 1023;

/// Default SPI priority (must be < PMR threshold 0xF0 to be forwarded).
const DEFAULT_PRIORITY: u8 = 0xA0;

// ── Gic driver ────────────────────────────────────────────────────────────────

pub struct Gic {
    gicd: StaticRef<GicdRegs>,
    gicc: StaticRef<GiccRegs>,
}

// SAFETY: Single-core bare-metal. StaticRef wraps NonNull which is !Sync by
// default, but we never access GIC registers from multiple concurrent contexts.
unsafe impl Sync for Gic {}

impl Gic {
    pub const fn new(gicd: StaticRef<GicdRegs>, gicc: StaticRef<GiccRegs>) -> Self {
        Self { gicd, gicc }
    }

    /// Initialise GIC for bare-metal single-CPU use.
    ///
    /// Call once before `enable_interrupt()` and before `cpsie i`.
    ///
    /// Sequence (ARM GIC TRM §3.1):
    ///  1. Disable Distributor
    ///  2. Disable + clear-pending all interrupts
    ///  3. Set all priorities to DEFAULT_PRIORITY
    ///  4. Route all SPIs to CPU0
    ///  5. Re-enable Distributor
    ///  6. Set PMR to 0xF0 (accept priorities 0x00–0xEF)
    ///  7. Enable CPU Interface
    pub fn init(&self) {
        let d = &self.gicd;
        let c = &self.gicc;

        // Number of 32-bit words needed: (ITLinesNumber+1), capped at our struct size.
        let n = (d.typer.read(GICD_TYPER::ITLinesNumber) as usize + 1).min(4);

        // 1. Disable Distributor
        d.ctlr.write(GICD_CTLR::EnableGrp0::CLEAR + GICD_CTLR::EnableGrp1::CLEAR);

        // 2. Disable and clear-pending all interrupts
        for i in 0..n {
            d.icenabler[i].set(0xFFFF_FFFF);
            d.icpendr[i].set(0xFFFF_FFFF);
        }

        // 3. Set all priorities
        let pri4 = (DEFAULT_PRIORITY as u32) * 0x0101_0101;
        for pr in d.ipriorityr.iter() {
            pr.set(pri4);
        }

        // 4. Route all SPIs to R5_0 (CPU interface 4 in ZynqMP GIC-400).
        //    ZynqMP GIC CPU interface layout: 0-3 = A53, 4 = R5_0, 5 = R5_1.
        //    ITARGETSR byte is a bitmask: bit 4 = 0x10 → CPU interface 4.
        //    itargetsr[0..7] are read-only (SGI/PPI).
        let tgt4: u32 = 0x1010_1010;
        for (i, tr) in d.itargetsr.iter().enumerate() {
            if i >= 8 {
                tr.set(tgt4);
            }
        }

        // 5. Re-enable Distributor
        d.ctlr.write(GICD_CTLR::EnableGrp0::SET);

        // 6. Accept all interrupts with priority < 0xF0
        c.pmr.write(GICC_PMR::Priority.val(0xF0));

        // 7. Enable CPU Interface
        c.ctlr.write(GICC_CTLR::EnableGrp0::SET);
    }

    // ── Per-interrupt control ─────────────────────────────────────────────────

    /// Enable interrupt `intid` at the Distributor.
    pub fn enable_interrupt(&self, intid: u32) {
        let idx = (intid / 32) as usize;
        let bit = intid % 32;
        if idx < self.gicd.isenabler.len() {
            self.gicd.isenabler[idx].set(1 << bit);
        }
    }

    /// Disable interrupt `intid` at the Distributor.
    pub fn disable_interrupt(&self, intid: u32) {
        let idx = (intid / 32) as usize;
        let bit = intid % 32;
        if idx < self.gicd.icenabler.len() {
            self.gicd.icenabler[idx].set(1 << bit);
        }
    }

    /// Set priority of `intid`. Lower value = higher urgency.
    pub fn set_priority(&self, intid: u32, priority: u8) {
        let word = (intid / 4) as usize;
        let shift = (intid % 4) * 8;
        if word < self.gicd.ipriorityr.len() {
            let old = self.gicd.ipriorityr[word].get();
            let new = (old & !(0xFF << shift)) | ((priority as u32) << shift);
            self.gicd.ipriorityr[word].set(new);
        }
    }

    // ── Acknowledge / EOI ─────────────────────────────────────────────────────

    /// Read GICC_IAR: acknowledge highest-priority pending interrupt.
    ///
    /// Returns `Some(intid)` — the interrupt is now Active in the GIC.
    /// Returns `None` if the read returned 1023 (spurious, no real interrupt).
    ///
    /// You MUST call `complete(intid)` after servicing the source.
    pub fn next_pending(&self) -> Option<u32> {
        let intid = self.gicc.iar.read(GICC_IAR::IntID);
        if intid == SPURIOUS { None } else { Some(intid) }
    }

    /// Write GICC_EOIR: signal End-of-Interrupt for `intid`.
    ///
    /// Call once per `next_pending()` that returned `Some`, after the interrupt
    /// source (e.g. UART RX FIFO) has been fully serviced.
    pub fn complete(&self, intid: u32) {
        self.gicc.eoir.write(GICC_EOIR::IntID.val(intid));
    }

    // ── Non-destructive pending check ─────────────────────────────────────────

    /// Returns `true` if any enabled interrupt is pending.
    ///
    /// Reads GICD_ISPENDR & GICD_ISENABLER — no side-effect.
    /// Safe to call from the main loop before deciding to `wfi`.
    pub fn has_pending(&self) -> bool {
        let d = &self.gicd;
        let n = (d.typer.read(GICD_TYPER::ITLinesNumber) as usize + 1).min(4);
        for i in 0..n {
            if d.ispendr[i].get() & d.isenabler[i].get() != 0 {
                return true;
            }
        }
        false
    }
}
