/* SPDX-License-Identifier: GPL-3.0-only */

/* The build places this library after the kernel. It runs in the calling app's context. */
ENTRY(librecalc_ui_draw)

SECTIONS
{
  .text __shared_flash : { *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .ARM.exidx : { *(.ARM.exidx .ARM.exidx.*) }
  .data : { *(.data .data.*) }
  .bss : { *(.bss .bss.* COMMON) }
}

ASSERT(SIZEOF(.data) + SIZEOF(.bss) == 0, "a shared library can't have mutable statics");
