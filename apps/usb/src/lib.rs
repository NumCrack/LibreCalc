// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::format;
use graphite_ui::Icon;
use librecalc_abi::{usb_read, usb_write, Error, USB_PACKET_SIZE};
use n0120_hardware::Key;

librecalc_abi::app!(
    "USB echo",
    main,
    graphite_ui::app_icon(Icon::CircleDashed, 0)
);

fn main() -> u32 {
    let mut buffer = [0; USB_PACKET_SIZE];
    let mut pending = None;
    let mut packets = 0u64;
    let mut bytes = 0u64;
    let mut error = None;

    graphite_ui::run(|ui| {
        if ui.take(Key::Back) {
            ui.exit(0);
            return;
        }

        if pending.is_none() {
            match usb_read(&mut buffer) {
                Ok(length) => {
                    pending = Some(length as usize);
                    error = None;
                }
                Err(Error::EAGAIN) => {}
                Err(failed) => error = Some(failed),
            }
        }
        if let Some(length) = pending {
            match usb_write(&buffer[..length]) {
                Ok(written) => {
                    pending = None;
                    packets += 1;
                    bytes += u64::from(written);
                    error = None;
                }
                Err(Error::EAGAIN) => {}
                Err(failed) => {
                    pending = None;
                    error = Some(failed);
                }
            }
        }

        ui.status_bar("USB echo");
        ui.column().grow(1).padding(12, 12).gap(8).show(|ui| {
            ui.text("Sends each packet back unchanged.");
            ui.text(&format!("{packets} packets / {bytes} bytes"));
            if let Some(error) = error {
                ui.text(&format!("USB error {}", error.code()));
            }
        });
        ui.repaint_after(10);
    })
}
