# SPDX-License-Identifier: GPL-3.0-only

BUILD ?= build
RENODE ?= renode
SYSROOT := $(shell rustc --print sysroot)
OBJCOPY := LD_LIBRARY_PATH=$(SYSROOT)/lib $(SYSROOT)/lib/rustlib/$(shell rustc --print host-tuple)/bin/rust-objcopy
LLD := LD_LIBRARY_PATH=$(SYSROOT)/lib $(SYSROOT)/lib/rustlib/$(shell rustc --print host-tuple)/bin/rust-lld -flavor gnu
CXX ?= c++

BOOTLOADER_BIN := $(BUILD)/librecalc-bootloader.bin
KERNEL_BIN := $(BUILD)/librecalc-kernel.bin
TRAMPOLINE_BIN := $(BUILD)/librecalc-bootloader-table.bin
APPS_BIN := $(BUILD)/apps.bin
LIBRARY_BIN := $(BUILD)/graphite-ui.bin
LIBRARY_ELF := $(BUILD)/graphite-ui.elf
LIBRARY_SYMBOLS := $(BUILD)/graphite-ui.sym
APP_SYMBOLS := $(BUILD)/app.sym
FIRMWARE_BIN := $(BUILD)/librecalc-firmware.bin
FLASH_START := 0x90000000
SHARED_EXPORTS := librecalc_ui_draw librecalc_ui_text_size librecalc_ui_character librecalc_i18n_lookup
APP_LINK := $(LLD) -T tools/app.ld --gc-sections
OUTPUT ?= $(BUILD)/custom-app
STATE ?= emulator/state
APPS := home $(filter-out home,$(notdir $(wildcard apps/*)))
BOOT ?= home
EMULATOR_DIR ?= ../N0120-Emulator
EMULATOR ?= $(EMULATOR_DIR)/target/dist/numworks-linux-$(shell uname -m)

.PHONY: all help clean bootloader kernel custom-app flash-virtual panel run-panel emulator run visual-test visual-update

all: bootloader kernel
	python3 tools/pack_dfu.py $(BOOTLOADER_BIN) $(TRAMPOLINE_BIN) $(FIRMWARE_BIN) $(BUILD)/librecalc.dfu

help:
	@echo 'make                         build the bootloader, kernel, and combined DFU'
	@echo 'make bootloader              build the bootloader DFU and raw artifacts'
	@echo 'make kernel                  build the apps and kernel; BOOT=<app> picks the app it boots,'
	@echo 'make custom-app APP=app.lca ADDRESS=0x... [OUTPUT=build/custom-app]'
	@echo 'make clean                   remove generated files'
	@echo 'make emulator                build the N0120 emulator in EMULATOR_DIR (default ../N0120-Emulator)'
	@echo 'make run                     build everything and open it in the emulator GUI'
	@echo 'make visual-test             replay tests/visual/scenarios.txt and compare LCD frames with goldens'
	@echo 'make visual-update           re-record the golden frames (review build/visual first)'

$(BUILD):
	mkdir -p $@

bootloader: | $(BUILD)
	cargo build --release --package librecalc-bootloader
	cp target/thumbv7em-none-eabihf/release/librecalc-bootloader $(BUILD)/librecalc-bootloader.elf
	$(OBJCOPY) -O binary --remove-section=.trampoline $(BUILD)/librecalc-bootloader.elf $(BOOTLOADER_BIN)
	$(OBJCOPY) -O binary --only-section=.trampoline $(BUILD)/librecalc-bootloader.elf $(TRAMPOLINE_BIN)
	python3 tools/pack_dfu.py $(BOOTLOADER_BIN) $(TRAMPOLINE_BIN) $(BUILD)/librecalc-bootloader.dfu

kernel: | $(BUILD)
	cargo build --release --package graphite-ui-library
	cargo build --release $(addprefix --package librecalc-,$(APPS)) $(if $(CRASH),--features librecalc-hello/crash)
	cargo build --release --package librecalc-kernel
	$(OBJCOPY) -O binary target/thumbv7em-none-eabihf/release/librecalc-kernel $(KERNEL_BIN)
	@set -eu; \
	kernel_size=$$(stat -c %s $(KERNEL_BIN)); \
	library_start=$$((($(FLASH_START) + kernel_size + 15) & ~15)); \
	$(LLD) -T tools/library.ld --gc-sections --defsym=__shared_flash=$$library_start \
		$(addprefix --undefined=,$(SHARED_EXPORTS)) target/thumbv7em-none-eabihf/release/libgraphite_ui_library.a -o $(LIBRARY_ELF); \
	$(OBJCOPY) -O binary $(LIBRARY_ELF) $(LIBRARY_BIN); \
	$(OBJCOPY) --only-keep-debug --strip-all $(addprefix --keep-symbol=,$(SHARED_EXPORTS)) $(LIBRARY_ELF) $(LIBRARY_SYMBOLS); \
	apps_start=$$(((library_start + $$(stat -c %s $(LIBRARY_BIN)) + 4095) & ~4095)); \
	boot_address=; \
	: > $(APPS_BIN); \
	for app in $(APPS); do \
		truncate -s %4096 $(APPS_BIN); \
		address=$$((apps_start + $$(stat -c %s $(APPS_BIN)))); \
		if [ "$$app" = "$(BOOT)" ]; then boot_address=$$address; fi; \
		$(LLD) -r -u _start -u __app_name -u __app_icon -u __app_flags -u __app_heap target/thumbv7em-none-eabihf/release/liblibrecalc_$$app.a -o $(BUILD)/$$app.lca; \
		$(APP_LINK) --just-symbols=$(LIBRARY_SYMBOLS) --defsym=__app_flash=$$address $(BUILD)/$$app.lca -o $(BUILD)/$$app.elf; \
		$(OBJCOPY) -O binary $(BUILD)/$$app.elf $(BUILD)/$$app.bin; \
		cat $(BUILD)/$$app.bin >> $(APPS_BIN); \
	done; \
	test -n "$$boot_address" || { echo "Unknown BOOT app: $(BOOT)" >&2; exit 1; }; \
	apps_end=$$((apps_start + $$(stat -c %s $(APPS_BIN)))); \
	custom_start=$$(((apps_end + 65535) & ~65535)); \
	cargo rustc --release --package librecalc-kernel -- \
		-C link-arg=--defsym=__apps_start=$$apps_start -C link-arg=--defsym=__apps_end=$$apps_end \
		-C link-arg=--defsym=__boot_app=$$boot_address -C link-arg=--defsym=__custom_apps_start=$$custom_start; \
	cp target/thumbv7em-none-eabihf/release/librecalc-kernel $(BUILD)/librecalc-kernel.elf; \
	$(OBJCOPY) -O binary $(BUILD)/librecalc-kernel.elf $(KERNEL_BIN); \
	test "$$(stat -c %s $(KERNEL_BIN))" = "$$kernel_size" || { echo "Kernel size changed after relinking" >&2; exit 1; }; \
	cp $(KERNEL_BIN) $(FIRMWARE_BIN); \
	truncate -s $$((library_start - $(FLASH_START))) $(FIRMWARE_BIN); \
	cat $(LIBRARY_BIN) >> $(FIRMWARE_BIN); \
	truncate -s $$((apps_start - $(FLASH_START))) $(FIRMWARE_BIN); \
	cat $(APPS_BIN) >> $(FIRMWARE_BIN); \
	$(OBJCOPY) --add-symbol=__custom_apps_start=$$custom_start,global $(LIBRARY_SYMBOLS) $(APP_SYMBOLS); \
	printf 'Custom app flash starts at 0x%08x\n' "$$custom_start"

custom-app:
	@test -n "$(APP)" && test -n "$(ADDRESS)" || { echo "Usage: make custom-app APP=app.lca ADDRESS=0x... [OUTPUT=build/custom-app]" >&2; exit 1; }
	$(APP_LINK) --just-symbols=$(APP_SYMBOLS) \
		--defsym=__app_flash=$(ADDRESS) "$(APP)" -o "$(OUTPUT).elf"
	$(OBJCOPY) -O binary "$(OUTPUT).elf" "$(OUTPUT).bin"

emulator:
	$(EMULATOR_DIR)/linux/build.sh

run: all
	$(EMULATOR) $(BUILD)/librecalc.dfu
