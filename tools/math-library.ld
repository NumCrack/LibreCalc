/* SPDX-License-Identifier: GPL-3.0-only */

ENTRY(LIBRECALC_MATH_TABLE)

SECTIONS
{
  .table __shared_flash : { KEEP(*(.librecalc_math_table)) }
  .text : { *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .ARM.exidx : { *(.ARM.exidx .ARM.exidx.*) }
  .data : { *(.data .data.*) }
  .bss : { *(.bss .bss.* COMMON) }
}

ASSERT(SIZEOF(.data) + SIZEOF(.bss) == 0, "a shared library can't have mutable statics");
