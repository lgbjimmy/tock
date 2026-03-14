# boards/zynqmp_r5_qemu/Makefile
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Copyright Tock Contributors 2026.

TARGET := armv7r-none-eabihf
BINARY := zynqmp_r5_qemu
ELF    := ../../target/$(TARGET)/release/$(BINARY)

# Override these on the command line:
#   make run QEMU=/path/to/qemu-system-aarch64 DTB=/path/to/zynqmp.dtb
QEMU   ?= qemu-system-aarch64
DTB    ?= $(error Please set DTB=/path/to/zynqmp.dtb)

.PHONY: all build run debug size nm objdump clean

all: build

build:
	cargo build --release

run: build
	$(QEMU) \
	  -machine arm-generic-fdt \
	  -dtb $(DTB) \
	  -device loader,file=$(ELF),cpu-num=4 \
	  -nographic \
	  -serial mon:stdio

debug: build
	$(QEMU) \
	  -machine arm-generic-fdt \
	  -dtb $(DTB) \
	  -device loader,file=$(ELF),cpu-num=4 \
	  -nographic -serial mon:stdio \
	  -s -S &
	arm-none-eabi-gdb $(ELF) \
	  -ex "target remote :1234" \
	  -ex "set architecture armv7" \
	  -ex "break _start" \
	  -ex "continue"

size:    build ; arm-none-eabi-size $(ELF)
nm:      build ; arm-none-eabi-nm --numeric-sort $(ELF) | grep -E "(vector|reset|stack|bss|data|_start|fpu)"
objdump: build ; arm-none-eabi-objdump -d -j .vectors -j .text $(ELF) | head -120

clean:
	cargo clean
