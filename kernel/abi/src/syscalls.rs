// SPDX-License-Identifier: GPL-3.0-only
use crate::Error;
use n0120_hardware::Rect;

#[allow(clippy::crate_in_macro_def)]
#[macro_export]
macro_rules! syscall_definitions {
    ($generate:ident $(, $owner:expr, $exit:expr, $allowed:expr, $number:expr, $registers:expr)?) => {
        $crate::$generate! {
            (owner, next $(, $owner, $exit, $allowed, $number, $registers)?);
            0x00 => fn os_version(buffer: &mut [u8]) -> &str {
                copy(env!("CARGO_PKG_VERSION"), buffer)
            }
            0x01 => fn abi_version(buffer: &mut [u8]) -> &str {
                copy("1.1.0", buffer)
            }
            0x02 => fn reset() -> () {
                n0120_hardware::reset()
            }
            0x03 => fn power_off() -> () {
                n0120_hardware::power_off()
            }
            0x10 => fn exit(code: u32) -> () {
                *next = Some(crate::process::exit(owner, Ok(code)));
                Ok(())
            }
            0x11 => fn launch(app: u32) -> u32 {
                let app = crate::process::app_at(app).ok_or(Error::EINVAL)?;
                *next = Some(crate::process::launch(owner, app)?);
                Ok(0)
            }
            0x12 => fn apps(headers: &mut [u32]) -> u32 {
                Ok(crate::process::apps(headers))
            }
            0x13 => fn pid() -> u32 {
                Ok(owner)
            }
            0x14 => fn pause() -> () {
                *next = Some(crate::process::pause(owner)?);
                Ok(())
            }
            0x1A => fn alloc(size: u32) -> u32 {
                let address = crate::memory::alloc(owner, size as usize, true)?;
                if owner != 0 {
                    crate::memory::map_pages(owner);
                }
                Ok(address as u32)
            }
            /// # Safety
            /// `address` must be a live allocation from `alloc`, with no remaining references.
            0x1B => unsafe fn free(address: u32) -> () {
                crate::memory::free(owner, address as usize)?;
                if owner != 0 {
                    crate::memory::map_pages(owner);
                }
                Ok(())
            }
            0x20 => fn display_push_rect(rect: Rect, pixels: &[u16]) -> () {
                n0120_hardware::push_rect(rect, pixels.iter().copied()).then_some(()).ok_or(Error::EINVAL)
            }
            0x21 => fn display_fill_rect(rect: Rect, color: u32) -> () {
                n0120_hardware::fill_rect(rect, color as u16).then_some(()).ok_or(Error::EINVAL)
            }
            0x22 => fn display_wait_for_vblank() -> () {
                n0120_hardware::wait_for_vblank().then_some(()).ok_or(Error::ETIMEDOUT)
            }
            0x40 => fn uptime() -> u64 {
                Ok(n0120_hardware::micros())
            }
            0x31 => fn wait_event(keys: u64, timeout_us: u32) -> u64 {
                Ok(crate::keyboard::wait_event(owner, next, keys, timeout_us))
            }
            0x41 => fn sleep_us(microseconds: u32) -> () {
                let end = n0120_hardware::micros() + u64::from(microseconds);
                while n0120_hardware::micros() < end {
                    n0120_hardware::sleep_until(end.min(crate::keyboard::screen_deadline(false).0));
                }
                Ok(())
            }
            0x50 => fn setting(key: u32) -> u32 {
                Ok(crate::settings::get(key))
            }
            0x51 => fn set_setting(key: u32, value: u32) -> () {
                crate::settings::set(key, value)?;
                if key == librecalc_abi::setting::BRIGHTNESS {
                    crate::keyboard::set_brightness(value);
                }
                Ok(())
            }
            0x60 => fn battery() -> u32 {
                let percent = n0120_hardware::battery_percentage().map_err(|_| Error::EIO)?;
                Ok(u32::from(percent) | u32::from(n0120_hardware::battery_is_charging()) << 8)
            }
            0x63 => fn get_time() -> u32 {
                Ok(n0120_hardware::get_time())
            }
            0x64 => fn set_time(hours: u32, minutes: u32, seconds: u32) -> () {
                let h = hours.min(23);
                let m = minutes.min(59);
                let s = seconds.min(59);
                crate::settings::set(librecalc_abi::setting::TIME, (h << 16) | (m << 8) | s)?;
                n0120_hardware::set_time(h, m, s);
                Ok(())
            }
            0x70 => fn usb_read(buffer: &mut [u8]) -> u32 {
                crate::usb::read(owner, buffer)
            }
            0x71 => fn usb_write(buffer: &[u8]) -> u32 {
                crate::usb::write(owner, buffer)
            }
            0x80 => fn store_read(key: &[u8], buffer: &mut [u8]) -> u32 {
                crate::storage::read(owner, key, buffer)
            }
            0x81 => fn store_write(key: &[u8], data: &[u8]) -> () {
                crate::storage::write(owner, key, data)
            }
            0x82 => fn store_delete(key: &[u8]) -> () {
                crate::storage::delete(owner, key)
            }
            0x83 => fn store_key(index: u32, buffer: &mut [u8]) -> u32 {
                crate::storage::key(owner, index, buffer)
            }
            0x84 => fn store_usage() -> u64 {
                crate::storage::usage(owner)
            }
            /// Storage that every app shares, such as the variables A to Z: same rules as `store_read`.
            0x85 => fn shared_read(key: &[u8], buffer: &mut [u8]) -> u32 {
                crate::storage::shared_read(owner, key, buffer)
            }
            0x86 => fn shared_write(key: &[u8], data: &[u8]) -> () {
                crate::storage::shared_write(owner, key, data)
            }
            0x87 => fn shared_delete(key: &[u8]) -> () {
                crate::storage::shared_delete(owner, key)
            }
            0x88 => fn shared_key(index: u32, buffer: &mut [u8]) -> u32 {
                crate::storage::shared_key(owner, index, buffer)
            }
            /// Copies the clipboard's text into `buffer` and returns its whole length, which may
            /// be larger than `buffer`. The clipboard lasts until the calculator restarts.
            0x90 => fn clipboard_read(buffer: &mut [u8]) -> u32 {
                crate::clipboard::read(buffer)
            }
            /// Replaces the clipboard's text. `EMSGSIZE` above `CLIPBOARD_SIZE` bytes.
            0x91 => fn clipboard_write(data: &[u8]) -> () {
                crate::clipboard::write(data)
            }
        }
    };
}

pub trait Arg: Sized {
    const REGISTERS: usize;

    fn encode(self, registers: &mut [u32]);
    /// # Safety
    /// `check` must only approve valid, initialized memory for the returned reference's lifetime,
    /// including exclusive access when its last argument is true.
    unsafe fn decode(
        registers: &[u32],
        check: impl FnOnce(u32, u32, bool) -> Result<(), Error>,
    ) -> Result<Self, Error>;
}

impl Arg for u32 {
    const REGISTERS: usize = 1;

    fn encode(self, registers: &mut [u32]) {
        registers[0] = self;
    }

    unsafe fn decode(
        registers: &[u32],
        _: impl FnOnce(u32, u32, bool) -> Result<(), Error>,
    ) -> Result<Self, Error> {
        Ok(registers[0])
    }
}

impl Arg for u64 {
    const REGISTERS: usize = 2;

    fn encode(self, registers: &mut [u32]) {
        (registers[0], registers[1]) = (self as u32, (self >> 32) as u32);
    }

    unsafe fn decode(
        registers: &[u32],
        _: impl FnOnce(u32, u32, bool) -> Result<(), Error>,
    ) -> Result<Self, Error> {
        Ok(u64::from(registers[0]) | u64::from(registers[1]) << 32)
    }
}

impl Arg for Rect {
    const REGISTERS: usize = 2;

    fn encode(self, registers: &mut [u32]) {
        registers[0] = u32::from(self.x as u16) | u32::from(self.y as u16) << 16;
        registers[1] = u32::from(self.width as u16) | u32::from(self.height as u16) << 16;
    }

    unsafe fn decode(
        registers: &[u32],
        _: impl FnOnce(u32, u32, bool) -> Result<(), Error>,
    ) -> Result<Self, Error> {
        Ok(Rect {
            x: registers[0] as i16,
            y: (registers[0] >> 16) as i16,
            width: registers[1] as i16,
            height: (registers[1] >> 16) as i16,
        })
    }
}

impl<T> Arg for &[T] {
    const REGISTERS: usize = 2;

    fn encode(self, registers: &mut [u32]) {
        registers[0] = self.as_ptr() as u32;
        registers[1] = self.len() as u32;
    }

    unsafe fn decode(
        registers: &[u32],
        check: impl FnOnce(u32, u32, bool) -> Result<(), Error>,
    ) -> Result<Self, Error> {
        let address = unsafe { checked::<T>(registers, check, false)? };
        Ok(unsafe { core::slice::from_raw_parts(address as *const T, registers[1] as usize) })
    }
}

impl<T> Arg for &mut [T] {
    const REGISTERS: usize = 2;

    fn encode(self, registers: &mut [u32]) {
        Arg::encode(&*self, registers);
    }

    unsafe fn decode(
        registers: &[u32],
        check: impl FnOnce(u32, u32, bool) -> Result<(), Error>,
    ) -> Result<Self, Error> {
        let address = unsafe { checked::<T>(registers, check, true)? };
        Ok(unsafe { core::slice::from_raw_parts_mut(address as *mut T, registers[1] as usize) })
    }
}
unsafe fn checked<T>(
    registers: &[u32],
    check: impl FnOnce(u32, u32, bool) -> Result<(), Error>,
    write: bool,
) -> Result<u32, Error> {
    let (address, length) = (registers[0], registers[1]);
    let bytes = length
        .checked_mul(size_of::<T>() as u32)
        .ok_or(Error::EFAULT)?;
    if bytes == 0 {
        return Ok(core::ptr::NonNull::<T>::dangling().as_ptr() as u32);
    }
    if !(address as usize).is_multiple_of(align_of::<T>()) {
        return Err(Error::EFAULT);
    }
    check(address, bytes, write)?;
    Ok(address)
}

pub trait Ret: Sized {
    fn encode(self) -> u64;
    /// # Safety
    /// `raw` must encode a valid `Self`; returned references must remain valid for their lifetime.
    unsafe fn decode(raw: u64) -> Result<Self, Error>;
}

impl Ret for () {
    fn encode(self) -> u64 {
        0
    }

    unsafe fn decode(_: u64) -> Result<Self, Error> {
        Ok(())
    }
}

impl Ret for u32 {
    fn encode(self) -> u64 {
        self.into()
    }

    unsafe fn decode(raw: u64) -> Result<Self, Error> {
        Ok(raw as u32)
    }
}

impl Ret for u64 {
    fn encode(self) -> u64 {
        self
    }

    unsafe fn decode(raw: u64) -> Result<Self, Error> {
        Ok(raw)
    }
}

impl Ret for &str {
    fn encode(self) -> u64 {
        self.as_ptr() as u64 | (self.len() as u64) << 32
    }

    unsafe fn decode(raw: u64) -> Result<Self, Error> {
        core::str::from_utf8(unsafe {
            core::slice::from_raw_parts(raw as u32 as *const u8, (raw >> 32) as usize)
        })
        .map_err(|_| Error::EABI)
    }
}

#[doc(hidden)]
#[macro_export]
macro_rules! app_calls {
    (($owner:ident, $exit:ident);
        $(
            $(#[$attr:meta])*
            $id:literal => $(unsafe $(@$u:tt)?)? fn $name:ident ($($arg:ident: $ty:ty),*) -> $ret:ty $body:block
        )*
    ) => {
        $(
            $(#[$attr])*
            #[allow(unused_mut, unused_assignments, unused_variables)]
            pub $(unsafe $($u)?)? fn $name($($arg: $ty),*) -> Result<$ret, Error> {
                let (mut registers, mut next) = ([0; 4], 0);
                $(
                    $crate::syscalls::Arg::encode($arg, &mut registers[next..]);
                    next += <$ty as $crate::syscalls::Arg>::REGISTERS;
                )*
                unsafe { <$ret as $crate::syscalls::Ret>::decode($crate::syscalls::call($id, registers)?) }
            }
        )*
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! kernel_dispatch {
    (($owner:ident, $exit:ident, $owner_value:expr, $exit_value:expr, $allowed:expr, $number:expr, $registers:expr);
        $(
            $(#[$attr:meta])*
            $id:literal => $(unsafe $(@$u:tt)?)? fn $name:ident ($($arg:ident: $ty:ty),*) -> $ret:ty $body:block
        )*
    ) => {{
        let $owner = $owner_value;
        let $exit = $exit_value;
        let registers: [u32; 4] = $registers;
        #[deny(unreachable_patterns)]
        match $number {
            #[allow(unused_mut, unused_assignments, unused_variables)]
            $($id => (|| -> Result<$ret, $crate::Error> {
                let mut next = 0;
                $(
                    let $arg = unsafe {
                        <$ty as $crate::syscalls::Arg>::decode(&registers[next..], $allowed)?
                    };
                    next += <$ty as $crate::syscalls::Arg>::REGISTERS;
                )*
                $body
            })().map($crate::syscalls::Ret::encode),)*
            _ => Err($crate::Error::ENOSYS),
        }
    }};
}

pub(crate) fn call(number: u32, [a0, a1, a2, a3]: [u32; 4]) -> Result<u64, Error> {
    let (status, low, high): (i32, u32, u32);
    unsafe {
        core::arch::asm!(
            "svc 0",
            in("r12") number,
            inlateout("r0") a0 => status,
            inlateout("r1") a1 => low,
            inlateout("r2") a2 => high,
            in("r3") a3,
        );
    }
    match status {
        0 => Ok(u64::from(low) | u64::from(high) << 32),
        error => Err(Error::from_code(error)),
    }
}
