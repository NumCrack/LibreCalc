#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only

import struct
import sys
import zlib
from pathlib import Path

# Each 4 MiB firmware slot ends with 1 MiB of saved storage, then 64 KiB of settings
# (FIRMWARE_CAPACITY in hardware/src/mmio.rs). The image must stay out of both: DFU only
# erases what it writes, so storage survives updates.
FIRMWARE_CAPACITY = 4 * 1024 * 1024 - 1024 * 1024 - 64 * 1024

assert len(sys.argv) in (4, 5), "Usage: pack_dfu.py BOOTLOADER TABLE [FIRMWARE] OUTPUT"
bootloader, trampoline, *firmware, output = map(Path, sys.argv[1:])
assert bootloader.stat().st_size <= 0x7FA00, "bootloader overlaps factory metadata"
assert trampoline.stat().st_size == 13 * 4


def build_dfu(pairs, dest: Path):
    elements = b""
    for address, path in pairs:
        data = path.read_bytes()
        elements += struct.pack("<II", address, len(data)) + data
    target = struct.pack(
        "<6sBI255sII", b"Target", 0, 1, b"LibreCalc N0120", len(elements), len(pairs)
    ) + elements
    image = struct.pack("<5sBIB", b"DfuSe", 1, 11 + len(target), 1) + target
    image += struct.pack("<HHHH3sB", 0, 0xA291, 0x0483, 0x011A, b"UFD", 16)
    dest.write_bytes(image + struct.pack("<I", zlib.crc32(image) ^ 0xFFFFFFFF))


ext_pairs = []
if firmware:
    assert 0 < firmware[0].stat().st_size <= FIRMWARE_CAPACITY, "firmware overlaps saved storage or is empty"
    ext_pairs = [(0x90000000, firmware[0])]
    build_dfu(ext_pairs, output.with_name(output.stem + "-ext.dfu"))

build_dfu([(0x08000000, bootloader), (0x0807FC00, trampoline), *ext_pairs], output)
