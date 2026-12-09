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

## License

LibreCalc is licensed under the GNU General Public License version 3 only.
See [LICENSE](LICENSE).

The LibreCalc Project is not affiliated with, or endorsed by NumWorks SAS.
