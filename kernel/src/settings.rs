// SPDX-License-Identifier: GPL-3.0-only
use librecalc_abi::{Error, setting};
use librecalc_i18n::Lang;
use n0120_hardware::{SETTINGS_END, SETTINGS_SIZE, SETTINGS_START, TRAMPOLINE};

// Trampoline sector 71 is slot A’s final 64 KiB erase block.
const SETTINGS_ERASE_SECTOR: u32 = 71;

fn records() -> impl Iterator<Item = [u32; 2]> {
    (SETTINGS_START..SETTINGS_END)
        .step_by(8)
        .map(|address| unsafe { (address as *const [u32; 2]).read_volatile() })
        .take_while(|[key, _]| *key != u32::MAX)
}

pub fn get(key: u32) -> u32 {
    let default = match key {
        setting::LANGUAGE => Lang::En as u32,
        _ => 0,
    };
    records()
        .filter(|[saved, _]| *saved == key)
        .last()
        .map_or(default, |[_, value]| value)
}

pub fn set(key: u32, value: u32) -> Result<(), Error> {
    if key as usize >= setting::COUNT {
        return Err(Error::EINVAL);
    }
    let used_bytes = records().count() as u32 * 8;
    if used_bytes < SETTINGS_SIZE {
        return write(SETTINGS_START + used_bytes, [key, value]);
    }
    let mut values: [u32; setting::COUNT] = core::array::from_fn(|other| get(other as u32));
    values[key as usize] = value;
    unsafe { ((*TRAMPOLINE).erase_sector)(SETTINGS_ERASE_SECTOR) };
    for ((address, key), value) in (SETTINGS_START..).step_by(8).zip(0..).zip(values) {
        write(address, [key, value])?;
    }
    Ok(())
}

fn write(address: u32, record: [u32; 2]) -> Result<(), Error> {
    unsafe { ((*TRAMPOLINE).write_memory)(address as *mut u8, record.as_ptr().cast(), 8) };
    if unsafe { (address as *const [u32; 2]).read_volatile() } != record {
        return Err(Error::EIO);
    }
    Ok(())
}
