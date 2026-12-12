// SPDX-License-Identifier: GPL-3.0-only
use core::cell::Cell;
use cortex_m::interrupt::Mutex;
use librecalc_abi::{Error, setting};
use librecalc_i18n::Lang;
use n0120_hardware::{SETTINGS_END, SETTINGS_START, TRAMPOLINE};

// Trampoline sector 71 is slot A’s final 64 KiB erase block.
const LEGACY_ERASE_SECTOR: u32 = 71;
const SIZE: usize = setting::COUNT * 4;
const SETTINGS: &[u8] = b"settings";

type Values = [u32; setting::COUNT];

static VALUES: Mutex<Cell<Option<Values>>> = Mutex::new(Cell::new(None));

fn default(key: usize) -> u32 {
    match key as u32 {
        setting::LANGUAGE => Lang::En as u32,
        _ => 0,
    }
}

fn legacy_records() -> impl Iterator<Item = [u32; 2]> {
    (SETTINGS_START..SETTINGS_END)
        .step_by(8)
        .map(|address| unsafe { (address as *const [u32; 2]).read_volatile() })
        .take_while(|[key, _]| *key != u32::MAX)
}

fn legacy_values() -> Values {
    let mut values = core::array::from_fn(default);
    for [key, value] in legacy_records() {
        if let Some(slot) = values.get_mut(key as usize) {
            *slot = value;
        }
    }
    values
}

fn legacy_blank() -> bool {
    (SETTINGS_START..SETTINGS_END)
        .step_by(4)
        .all(|address| unsafe { (address as *const u32).read_volatile() } == u32::MAX)
}

fn save(values: &Values) -> Result<(), Error> {
    let mut bytes = [0; SIZE];
    for (chunk, value) in bytes.chunks_exact_mut(4).zip(values) {
        chunk.copy_from_slice(&value.to_le_bytes());
    }
    crate::storage::kernel_write(SETTINGS, &bytes)
}

pub fn init() {
    let mut bytes = [0; SIZE];
    let values = match crate::storage::kernel_read(SETTINGS, &mut bytes) {
        Ok(length) => {
            let saved = (length as usize).min(SIZE) / 4;
            let mut values: Values = core::array::from_fn(default);
            for (value, chunk) in values[..saved].iter_mut().zip(bytes.chunks_exact(4)) {
                *value = u32::from_le_bytes(chunk.try_into().unwrap());
            }
            values
        }
        Err(Error::ENOENT) => {
            let values = legacy_values();
            if save(&values).is_err() {
                set_values(values);
                return;
            }
            values
        }
        Err(_) => {
            set_values(legacy_values());
            return;
        }
    };
    set_values(values);
    if !legacy_blank() {
        unsafe { ((*TRAMPOLINE).erase_sector)(LEGACY_ERASE_SECTOR) };
    }
}

fn set_values(values: Values) {
    cortex_m::interrupt::free(|cs| VALUES.borrow(cs).set(Some(values)));
}

fn values() -> Values {
    cortex_m::interrupt::free(|cs| VALUES.borrow(cs).get()).expect("settings not initialized")
}

pub fn get(key: u32) -> u32 {
    values().get(key as usize).copied().unwrap_or(0)
}

pub fn set(key: u32, value: u32) -> Result<(), Error> {
    let mut values = values();
    let slot = values.get_mut(key as usize).ok_or(Error::EINVAL)?;
    if *slot == value {
        return Ok(());
    }
    *slot = value;
    save(&values)?;
    set_values(values);
    Ok(())
}
