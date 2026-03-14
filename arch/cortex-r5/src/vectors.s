/* Licensed under the Apache License, Version 2.0 or the MIT License. */
/* SPDX-License-Identifier: Apache-2.0 OR MIT                          */
/* Copyright Tock Contributors 2026.                                   */

    .syntax unified
    .arm

/* ===========================================================================
 * Exception Vector Table
 * ===========================================================================*/
    .section .vectors, "ax"
    .align 5
    .global _vector_table
    .type   _vector_table, %function
_vector_table:
    ldr  pc, _v_reset
    ldr  pc, _v_undef
    ldr  pc, _v_svc
    ldr  pc, _v_pabt
    ldr  pc, _v_dabt
    nop
    ldr  pc, _v_irq
    ldr  pc, _v_fiq

_v_reset: .word _reset_handler
_v_undef: .word _undefined_instruction_handler
_v_svc:   .word _svc_handler
_v_pabt:  .word _prefetch_abort_handler
_v_dabt:  .word _data_abort_handler
_v_irq:   .word _irq_handler
_v_fiq:   .word _fiq_handler

/* ===========================================================================
 * _reset_handler
 * ===========================================================================*/
    .section .text._reset_handler, "ax"
    .global _reset_handler
    .type   _reset_handler, %function
_reset_handler:
    /* 1. Mask all interrupts (IRQ + FIQ) */
    cpsid   if

    /* 2. Write vector table base address (VBAR) to CP15 */
    ldr     r0, _r_vector_table
    mcr     p15, 0, r0, c12, c0, 0

    /* 3. Invalidate I-cache and branch predictor */
    mov     r0, #0
    mcr     p15, 0, r0, c7, c5, 0
    mcr     p15, 0, r0, c7, c5, 6
    isb     sy

    /* 4. Set up stack pointer for each CPU mode */
    cps     #0x11
    ldr     sp, _r_fiq_stack_top
    cps     #0x12
    ldr     sp, _r_irq_stack_top
    cps     #0x17
    ldr     sp, _r_abt_stack_top
    cps     #0x1B
    ldr     sp, _r_und_stack_top
    cps     #0x1F
    ldr     sp, _r_sys_stack_top
    cps     #0x13
    ldr     sp, _r_svc_stack_top

    /* 5. Initialize FPU */
    bl      __fpu_init

    /* 6. Zero BSS and copy initialized data */
    ldr     r4, _r_bss_start
    ldr     r5, _r_bss_end
    mov     r6, #0
.Lbss_loop:
    cmp     r4, r5
    strlt   r6, [r4], #4
    blt     .Lbss_loop

    ldr     r4, _r_etext
    ldr     r5, _r_data_start
    ldr     r6, _r_data_end
.Ldata_loop:
    cmp     r5, r6
    ldrlt   r7, [r4], #4
    strlt   r7, [r5], #4
    blt     .Ldata_loop

    dsb     sy
    isb     sy

    /* Jump to Rust entry point */
    bl      _start

.Lhang:
    wfi
    b       .Lhang

/* Literal pool */
.align 2
_r_vector_table:   .word _vector_table
_r_fiq_stack_top:  .word __fiq_stack_top
_r_irq_stack_top:  .word __irq_stack_top
_r_abt_stack_top:  .word __abt_stack_top
_r_und_stack_top:  .word __und_stack_top
_r_sys_stack_top:  .word __sys_stack_top
_r_svc_stack_top:  .word __svc_stack_top
_r_bss_start:      .word __bss_start__
_r_bss_end:        .word __bss_end__
_r_etext:          .word __etext
_r_data_start:     .word __data_start__
_r_data_end:       .word __data_end__
    .size _reset_handler, . - _reset_handler

/* ===========================================================================
 * Exception stubs
 * ===========================================================================*/
    .section .text.exception_stubs, "ax"

.macro EXCEPTION_STUB name handler
    .weak   \name
    .type   \name, %function
\name:
    push    {r0-r12, lr}
    mrs     r0, spsr
    push    {r0}
    mov     r0, sp
    bl      \handler
    pop     {r0}
    msr     spsr_cxsf, r0
    ldm     sp!, {r0-r12, pc}^
    .size \name, . - \name
.endm

EXCEPTION_STUB _undefined_instruction_handler, r5_undefined_instruction_handler
EXCEPTION_STUB _svc_handler, r5_svc_handler
EXCEPTION_STUB _irq_handler, r5_irq_handler
EXCEPTION_STUB _fiq_handler, r5_fiq_handler

/* Abort stubs: read IFSR/DFSR and IFAR/DFAR before calling Rust handler */
    .global _prefetch_abort_handler
_prefetch_abort_handler:
    sub     lr, lr, #4
    push    {r0-r12, lr}
    mrs     r0, spsr
    push    {r0}
    mrc     p15, 0, r1, c5, c0, 1
    mrc     p15, 0, r2, c6, c0, 2
    mov     r0, sp
    bl      r5_prefetch_abort_handler
    pop     {r0}
    msr     spsr_cxsf, r0
    ldm     sp!, {r0-r12, pc}^

    .global _data_abort_handler
_data_abort_handler:
    sub     lr, lr, #8
    push    {r0-r12, lr}
    mrs     r0, spsr
    push    {r0}
    mrc     p15, 0, r1, c5, c0, 0
    mrc     p15, 0, r2, c6, c0, 0
    mov     r0, sp
    bl      r5_data_abort_handler
    pop     {r0}
    msr     spsr_cxsf, r0
    ldm     sp!, {r0-r12, pc}^

/* ===========================================================================
 * FPU Initialization
 * ===========================================================================*/
#ifndef FPU_ENABLED
    .section .text.__fpu_init, "ax"
    .weak   __fpu_init
    .type   __fpu_init, %function
__fpu_init:
    bx      lr
    .size __fpu_init, . - __fpu_init
#else
    .section .text.__fpu_init_real, "ax"
    .global __fpu_init
    .type   __fpu_init, %function
__fpu_init:
    /* CP15 CPACR: grant full access to CP10 and CP11 (FPU/VFP) */
    mrc     p15, 0, r1, c1, c0, 2
    orr     r1, r1, #0xF00000
    mcr     p15, 0, r1, c1, c0, 2
    isb     sy
    /* Enable VFP by setting FPEXC.EN */
    vmrs    r1, fpexc
    orr     r1, r1, #0x40000000
    vmsr    fpexc, r1
    bx      lr
    .size __fpu_init, . - __fpu_init
#endif
