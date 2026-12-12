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

## USB example

Open **USB echo** from the launcher. It echoes binary packets, including empty
packets, and shows the number of packets and bytes queued back to the host.
It keeps an unsent packet when USB is busy and retries on the next UI frame.

With PyUSB installed on a computer that has permission to access the device:

```python
import usb.core

device = usb.core.find(idVendor=0x0483, idProduct=0xA291)
assert device is not None, "Calculator not connected"
device.set_configuration()
device.write(0x01, b"hello", timeout=2000)
assert bytes(device.read(0x81, 64, timeout=2000)) == b"hello"
```

Apps use `librecalc_abi::usb_read` and `usb_write` with packets up to
`USB_PACKET_SIZE` bytes. `EAGAIN` means retry later; `EPIPE` means unplugged.
Pausing, closing or crashing the owning app disconnects and reconnects USB;
the host must reopen the device. Command formats belong to the app and host.

## Saved storage

Apps can keep data across restarts with `librecalc_abi::store_read`, `store_write`,
`store_delete`, `store_key` (to list keys) and `store_usage`. Each app sees only its own keys,
which the kernel files under the app's name. Keys are 1 to 64 bytes and values up to 32 KiB.

The data lives in the 1 MiB of external flash just below the settings (`STORAGE_START` in
`hardware/src/mmio.rs`), so the firmware image can be at most 4 MiB − 1 MiB − 64 KiB.
Flashing `librecalc.dfu` or `librecalc-ext.dfu` with DFU only erases what it writes, so
updates keep saved data.

The kernel keeps the settings there too, as one record under a reserved name no app can have.
On the first boot after an update it copies them from the old settings log, then erases that log.

The storage format is in `kernel/store`: a log of records with CRCs in two banks, built so
that a power cut loses at most the write it interrupted. Its tests simulate flash and cut the
power at random points:

```sh
cargo test -p librecalc-store --target x86_64-unknown-linux-gnu
```

## License

LibreCalc is licensed under the GNU General Public License version 3 only.
See [LICENSE](LICENSE).

The LibreCalc Project is not affiliated with, or endorsed by NumWorks SAS.

## Shared variables and clipboard

The variables `Ans` and `A` to `Z` belong to every app: `graphite_ui::shared::{variable,
set_variable, variables}` read and write them, as text in the calculation app's syntax. They are
kept with `shared_read`, `shared_write`, `shared_delete` and `shared_key`, which work like the
`store_*` calls on keys all apps share.

The clipboard (`clipboard_read`, `clipboard_write`, at most `CLIPBOARD_SIZE` bytes) lives in RAM
until the calculator restarts. In every app, SHIFT + x,n,t copies and SHIFT + toolbox pastes:
`Ui::take_copy` and `Ui::take_paste` report those presses, and text fields handle them already.

## Power

Idle for 30 seconds, the screen dims; after a minute it goes dark (the next key press only lights
it up). After the **Sleep after** time in Settings (5 minutes by default, `AUTO_OFF`), the
calculator sleeps as if ON/OFF had been pressed, unless USB powers it; ON/OFF wakes it with every
app as it was. Home warns once at 10 % battery, and the kernel shuts down when the battery stays
below 3.5 V for 10 seconds without charging, before a brown-out can interrupt a flash write.
