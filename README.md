# LibreCalc

LibreCalc is an experimental, independent operating system project for the
NumWorks N0120 calculator.

## Installation
You need an exploit like [Wirehax](https://github.com/NumCrack/Wirehax) or [Librehax](https://librehax.andrei1010.dev/) to unlock the stock bootloader and overwrite it with LibreCalc.

If you want to install LibreCalc using SWD, check https://blog.ayabusa.dev/2025/11/07/lets-create-an-os-for-the-numworks-a-different-approach-part-2/

## Workspace
- `bootloader/` is the bootloader that lives in the internal flash. Its goal is to boot the kernel from external flash, and to provide a DFU interface for flashing.
- `kernel/` is the kernel that lives in the external flash. It is responsible for providing safe access to the hardware for the userspace.
- `hardware/` is the shared hardware library.

## Requirements

- Rustup
- GNU Make
- Python 3
- `arm-none-eabi-gcc`, for the computer algebra system ([Eigenmath](vendor/eigenmath/README.md), in C)

Rustup reads `rust-toolchain.toml` and installs the pinned compiler, formatter,
linter, editor engine, and Cortex-M target.

## Build

```sh
make all
```

This creates:

- `build/librecalc-bootloader.{elf,bin}`
- `build/librecalc-bootloader-table.bin`
- `build/librecalc-bootloader.dfu`, containing the bootloader and its matching Epsilon call table.
- `build/librecalc-kernel.{elf,bin}`
- `build/librecalc-firmware.bin`, with the kernel, shared Graphite UI and translations, and bundled apps packed in order.
- `build/librecalc.dfu`, containing the bootloader, call table, and packed firmware, and `build/librecalc-ext.dfu`, containing only the packed firmware.

Build only the bootloader with `make bootloader`, or builtin apps + the kernel with `make kernel`.

Use `build/librecalc-bootloader.dfu` to update the bootloader and call table together
while keeping the external firmware.

To finish linking a custom `.lca`, use the `build/app.sym` from the installed
firmware build. Pass the app's assigned flash address as `ADDRESS`. For the first
custom app, use the address printed by `make kernel`.

```sh
make custom-app APP=example.lca ADDRESS=0x900d0000
```

Replace the example address with the assigned address. The command produces
`build/custom-app.bin` for that address.

## Emulator and visual tests

LibreCalc runs in the [N0120 emulator](https://github.com/NumCrack/N0120-Emulator/).
Clone it next to this repository, then:

```sh
make emulator      # build ../N0120-Emulator
make run           # open build/librecalc.dfu in the emulator (set Keyboard: Revised)
make visual-test   # replay tests/visual/scenarios.txt and compare screenshots
```

See [AGENTS.md](AGENTS.md) for headless screenshots, GDB, and known emulator limitations.

## License

LibreCalc is licensed under the GNU General Public License version 3 only.
See [LICENSE](LICENSE).

The LibreCalc Project is not affiliated with, or endorsed by NumWorks SAS.
