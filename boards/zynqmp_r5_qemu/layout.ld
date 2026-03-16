/* Licensed under the Apache License, Version 2.0 or the MIT License.
 * SPDX-License-Identifier: Apache-2.0 OR MIT
 * Copyright Tock Contributors 2026.
 *
 * Complete linker script for QEMU ZynqMP R5_0 (arm-generic-fdt).
 * Self-contained — no INCLUDE of shared files outside this board folder.
 *
 * Memory map:
 *   ATCM  0x00000000  64 KiB  — vector table (VBAR base)
 *   DDR   0x04000000  256 MiB — kernel text + data + stacks
 */

MEMORY {
    ATCM (rwx) : ORIGIN = 0x00000000, LENGTH = 64K
    DDR  (rwx) : ORIGIN = 0x04000000, LENGTH = 256M
}

__stack_size_fiq = 0x0200;
__stack_size_irq = 0x0800;
__stack_size_abt = 0x0400;
__stack_size_und = 0x0200;
__stack_size_sys = 0x1000;
__stack_size_svc = 0x2000;

ENTRY(_reset_handler)

SECTIONS {
    .vectors ORIGIN(ATCM) : {
        KEEP(*(.vectors))
    } > ATCM

    .text ORIGIN(DDR) : {
        KEEP(*(.text._reset_handler))
        *(.text.exception_stubs)
        *(.text.__fpu_init)
        *(.text .text.*)
        *(.rodata .rodata.*)
        . = ALIGN(4);
    } > DDR

    __etext = .;

    .data : AT(__etext) {
        __data_start__ = .;
        *(.data .data.*)
        . = ALIGN(4);
        __data_end__ = .;
    } > DDR

    .bss (NOLOAD) : {
        . = ALIGN(4);
        __bss_start__ = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(4);
        __bss_end__ = .;
    } > DDR

    .tock_kernel_attributes : {
        *(.tock.attr.*)
        . = ALIGN(4);
    } > DDR

    .stacks (NOLOAD) : {
        . = ALIGN(8);
        __fiq_stack_bottom = .;  . += __stack_size_fiq;  __fiq_stack_top = .;
        . = ALIGN(8);
        __irq_stack_bottom = .;  . += __stack_size_irq;  __irq_stack_top = .;
        . = ALIGN(8);
        __abt_stack_bottom = .;  . += __stack_size_abt;  __abt_stack_top = .;
        . = ALIGN(8);
        __und_stack_bottom = .;  . += __stack_size_und;  __und_stack_top = .;
        . = ALIGN(8);
        __sys_stack_bottom = .;  . += __stack_size_sys;  __sys_stack_top = .;
        . = ALIGN(8);
        __svc_stack_bottom = .;  . += __stack_size_svc;  __svc_stack_top = .;
    } > DDR

    PROVIDE(__heap_start = __svc_stack_top);

    /DISCARD/ : {
        *(.ARM.exidx*)
        *(.ARM.extab*)
        *(.note*)
        *(.comment)
    }
}
