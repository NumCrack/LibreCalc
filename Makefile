# SPDX-License-Identifier: GPL-3.0-only

BUILD ?= build
SYSROOT := $(shell rustc --print sysroot)
RUSTLIB := $(SYSROOT)/lib/rustlib/$(shell rustc --print host-tuple)/bin
OBJCOPY := LD_LIBRARY_PATH=$(SYSROOT)/lib $(RUSTLIB)/rust-objcopy
LLD := LD_LIBRARY_PATH=$(SYSROOT)/lib $(RUSTLIB)/rust-lld -flavor gnu

BOOTLOADER_BIN := $(BUILD)/librecalc-bootloader.bin
KERNEL_BIN := $(BUILD)/librecalc-kernel.bin
TRAMPOLINE_BIN := $(BUILD)/librecalc-bootloader-table.bin
APPS_BIN := $(BUILD)/apps.bin
LIBRARY_BIN := $(BUILD)/graphite-ui.bin
LIBRARY_ELF := $(BUILD)/graphite-ui.elf
LIBRARY_SYMBOLS := $(BUILD)/graphite-ui.sym
FIRMWARE_BIN := $(BUILD)/librecalc-firmware.bin
FLASH_START := 0x90000000
SHARED_EXPORTS := librecalc_ui_draw librecalc_ui_text_size librecalc_ui_key_text librecalc_i18n_lookup
LAST_APPS := units settings usb
APPS := home $(filter-out home $(LAST_APPS),$(sort $(notdir $(wildcard apps/*)))) $(LAST_APPS)

.PHONY: all bootloader kernel

all: bootloader kernel
	python3 tools/pack_dfu.py $(BOOTLOADER_BIN) $(TRAMPOLINE_BIN) $(FIRMWARE_BIN) $(BUILD)/librecalc.dfu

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
	cargo build --release $(addprefix --package librecalc-,$(APPS))
	cargo build --release --package librecalc-kernel
	$(OBJCOPY) -O binary target/thumbv7em-none-eabihf/release/librecalc-kernel $(KERNEL_BIN)
	@set -eu; \
	page_size=4096; \
	kernel_size=$$(stat -c %s $(KERNEL_BIN)); \
	library_start=$$((($(FLASH_START) + kernel_size + 15) & ~15)); \
	$(LLD) -T tools/library.ld --gc-sections --defsym=__shared_flash=$$library_start \
		$(addprefix --undefined=,$(SHARED_EXPORTS)) target/thumbv7em-none-eabihf/release/libgraphite_ui_library.a -o $(LIBRARY_ELF); \
	$(OBJCOPY) -O binary $(LIBRARY_ELF) $(LIBRARY_BIN); \
	$(OBJCOPY) --only-keep-debug --strip-all $(addprefix --keep-symbol=,$(SHARED_EXPORTS)) $(LIBRARY_ELF) $(LIBRARY_SYMBOLS); \
	apps_start=$$(((library_start + $$(stat -c %s $(LIBRARY_BIN)) + page_size - 1) & ~(page_size - 1))); \
	: > $(APPS_BIN); \
	for app in $(APPS); do \
		truncate -s %$$page_size $(APPS_BIN); \
		address=$$((apps_start + $$(stat -c %s $(APPS_BIN)))); \
		$(LLD) -T tools/app.ld --gc-sections --just-symbols=$(LIBRARY_SYMBOLS) --defsym=__app_flash=$$address \
			-u _start -u __app_name -u __app_icon -u __app_flags -u __app_heap \
			target/thumbv7em-none-eabihf/release/liblibrecalc_$$app.a -o $(BUILD)/$$app.elf; \
		$(OBJCOPY) -O binary $(BUILD)/$$app.elf $(BUILD)/$$app.bin; \
		cat $(BUILD)/$$app.bin >> $(APPS_BIN); \
	done; \
	apps_end=$$((apps_start + $$(stat -c %s $(APPS_BIN)))); \
	cargo rustc --release --package librecalc-kernel -- \
		-C link-arg=--defsym=__apps_start=$$apps_start -C link-arg=--defsym=__apps_end=$$apps_end \
		-C link-arg=--defsym=__boot_app=$$apps_start; \
	cp target/thumbv7em-none-eabihf/release/librecalc-kernel $(BUILD)/librecalc-kernel.elf; \
	$(OBJCOPY) -O binary $(BUILD)/librecalc-kernel.elf $(KERNEL_BIN); \
	test "$$(stat -c %s $(KERNEL_BIN))" = "$$kernel_size" || { echo "Kernel size changed after relinking" >&2; exit 1; }; \
	cp $(KERNEL_BIN) $(FIRMWARE_BIN); \
	truncate -s $$((library_start - $(FLASH_START))) $(FIRMWARE_BIN); \
	cat $(LIBRARY_BIN) >> $(FIRMWARE_BIN); \
	truncate -s $$((apps_start - $(FLASH_START))) $(FIRMWARE_BIN); \
	cat $(APPS_BIN) >> $(FIRMWARE_BIN)
