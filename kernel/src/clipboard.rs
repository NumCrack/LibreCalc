// SPDX-License-Identifier: GPL-3.0-only
use core::cell::RefCell;
use cortex_m::interrupt::Mutex;
use librecalc_abi::{CLIPBOARD_SIZE, Error};

static CLIPBOARD: Mutex<RefCell<([u8; CLIPBOARD_SIZE], usize)>> =
    Mutex::new(RefCell::new(([0; CLIPBOARD_SIZE], 0)));

pub fn read(buffer: &mut [u8]) -> Result<u32, Error> {
    cortex_m::interrupt::free(|cs| {
        let (data, length) = &*CLIPBOARD.borrow(cs).borrow();
        let copied = (*length).min(buffer.len());
        buffer[..copied].copy_from_slice(&data[..copied]);
        Ok(*length as u32)
    })
}

pub fn write(text: &[u8]) -> Result<(), Error> {
    if text.len() > CLIPBOARD_SIZE {
        return Err(Error::EMSGSIZE);
    }
    cortex_m::interrupt::free(|cs| {
        let (data, length) = &mut *CLIPBOARD.borrow(cs).borrow_mut();
        data[..text.len()].copy_from_slice(text);
        *length = text.len();
    });
    Ok(())
}
