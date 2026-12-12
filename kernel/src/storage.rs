// SPDX-License-Identifier: GPL-3.0-only
use core::cell::Cell;
use cortex_m::interrupt::Mutex;
use librecalc_abi::{AppHeader, Error};
use librecalc_store::{BLOCK_SIZE, Flash, Store};
use n0120_hardware::{EXTERNAL_FLASH_START, STORAGE_SIZE, STORAGE_START, TRAMPOLINE};

static STORE: Mutex<Cell<Option<Store>>> = Mutex::new(Cell::new(None));

/// The name the kernel files its own records under. App names end at their first NUL, so no app
/// can have it.
const KERNEL: &[u8] = b"\0kernel";
const SHARED: &[u8] = b"\0shared";

struct Region;

impl Flash for Region {
    fn size(&self) -> u32 {
        STORAGE_SIZE
    }

    fn read(&self, offset: u32, buffer: &mut [u8]) {
        let source = (STORAGE_START + offset) as *const u8;
        unsafe { core::ptr::copy_nonoverlapping(source, buffer.as_mut_ptr(), buffer.len()) };
    }

    fn program(&mut self, offset: u32, data: &[u8]) {
        let mut stage = [0u8; 256];
        for (index, chunk) in data.chunks(stage.len()).enumerate() {
            let stage = &mut stage[..chunk.len()];
            stage.copy_from_slice(chunk);
            let target = STORAGE_START + offset + (index * 256) as u32;
            unsafe { ((*TRAMPOLINE).write_memory)(target as *mut u8, stage.as_ptr(), stage.len()) };
        }
    }

    fn erase(&mut self, block: u32) {
        let first = (STORAGE_START - EXTERNAL_FLASH_START) / BLOCK_SIZE + 8;
        unsafe { ((*TRAMPOLINE).erase_sector)(first + block) };
    }
}

fn error(error: librecalc_store::Error) -> Error {
    match error {
        librecalc_store::Error::NotFound => Error::ENOENT,
        librecalc_store::Error::NoSpace => Error::ENOSPC,
        librecalc_store::Error::TooLarge => Error::EMSGSIZE,
        librecalc_store::Error::Invalid => Error::EINVAL,
        librecalc_store::Error::Io => Error::EIO,
    }
}

fn with<R>(
    operation: impl FnOnce(&mut Store, &mut Region) -> Result<R, librecalc_store::Error>,
) -> Result<R, Error> {
    let region = &mut Region;
    let mut store = match cortex_m::interrupt::free(|cs| STORE.borrow(cs).get()) {
        Some(store) => store,
        None => Store::mount(region).map_err(error)?,
    };
    let result = operation(&mut store, region);
    cortex_m::interrupt::free(|cs| STORE.borrow(cs).set(Some(store)));
    result.map_err(error)
}

fn name(owner: u32) -> Result<&'static [u8], Error> {
    let app: &'static AppHeader = crate::process::app(owner).ok_or(Error::EACCES)?;
    Ok(app.name().as_bytes())
}

pub fn read(owner: u32, key: &[u8], buffer: &mut [u8]) -> Result<u32, Error> {
    let name = name(owner)?;
    with(|store, region| store.read(region, name, key, buffer))
}

pub fn write(owner: u32, key: &[u8], data: &[u8]) -> Result<(), Error> {
    let name = name(owner)?;
    with(|store, region| store.write(region, name, key, data))
}

pub fn delete(owner: u32, key: &[u8]) -> Result<(), Error> {
    let name = name(owner)?;
    with(|store, region| store.delete(region, name, key))
}

pub fn key(owner: u32, index: u32, buffer: &mut [u8]) -> Result<u32, Error> {
    let name = name(owner)?;
    with(|store, region| store.key(region, name, index, buffer))
}

pub fn usage(owner: u32) -> Result<u64, Error> {
    name(owner)?;
    with(|store, region| {
        let (used, capacity) = store.usage(region);
        Ok(u64::from(used) | u64::from(capacity) << 32)
    })
}

pub fn shared_read(owner: u32, key: &[u8], buffer: &mut [u8]) -> Result<u32, Error> {
    name(owner)?;
    with(|store, region| store.read(region, SHARED, key, buffer))
}

pub fn shared_write(owner: u32, key: &[u8], data: &[u8]) -> Result<(), Error> {
    name(owner)?;
    with(|store, region| store.write(region, SHARED, key, data))
}

pub fn shared_delete(owner: u32, key: &[u8]) -> Result<(), Error> {
    name(owner)?;
    with(|store, region| store.delete(region, SHARED, key))
}

pub fn shared_key(owner: u32, index: u32, buffer: &mut [u8]) -> Result<u32, Error> {
    name(owner)?;
    with(|store, region| store.key(region, SHARED, index, buffer))
}

pub fn kernel_read(key: &[u8], buffer: &mut [u8]) -> Result<u32, Error> {
    with(|store, region| store.read(region, KERNEL, key, buffer))
}

pub fn kernel_write(key: &[u8], data: &[u8]) -> Result<(), Error> {
    with(|store, region| store.write(region, KERNEL, key, data))
}
