// SPDX-License-Identifier: GPL-3.0-only
use core::cell::{Cell, RefCell};
use cortex_m::interrupt::Mutex;
use librecalc_abi::Error;
use n0120_hardware::{
    Backlight,
    keyboard::{Key, wait_for_key_or_deadline},
    micros,
};

static STATE: Mutex<Cell<(u64, bool, u8)>> = Mutex::new(Cell::new((0, false, 0)));
type Screen = (Backlight, u8, Option<u64>);
static SCREEN: Mutex<RefCell<Option<Screen>>> = Mutex::new(RefCell::new(None));

const FORCE_CLOSE: u64 = 1 << Key::Shift as u8 | 1 << Key::Alpha as u8 | 1 << Key::Home as u8;
const SCREEN_TIMEOUT: u64 = 30_000_000;

pub fn set_brightness(level: u32) {
    let level = if level == 0 { 8 } else { level.min(Backlight::MAX_LEVEL.into()) as u8 };
    cortex_m::interrupt::free(|cs| {
        let mut screen = SCREEN.borrow(cs).borrow_mut();
        let blank_at = Some(micros() + SCREEN_TIMEOUT);
        match screen.as_mut() {
            Some((backlight, saved, deadline)) => {
                *saved = level;
                *deadline = blank_at;
                backlight.set_level(level);
            }
            None => *screen = Some((Backlight::new(level), level, blank_at)),
        }
    });
}

pub fn screen_deadline(key_held: bool) -> u64 {
    let now = micros();
    cortex_m::interrupt::free(|cs| {
        let mut screen = SCREEN.borrow(cs).borrow_mut();
        let (backlight, level, blank_at) = screen.as_mut().unwrap();
        if key_held || n0120_hardware::usb_powered() {
            if blank_at.is_none() {
                backlight.set_level(*level);
            }
            *blank_at = Some(now + SCREEN_TIMEOUT);
        } else if blank_at.is_some_and(|deadline| now >= deadline) {
            backlight.turn_off();
            *blank_at = None;
        }
        blank_at.unwrap_or(u64::MAX)
    })
}

pub fn wait_event(owner: u32, next: &mut Option<usize>, previous: u64, timeout_us: u32) -> u64 {
    let end = micros() + u64::from(timeout_us);
    loop {
        let mut raw = n0120_hardware::read_keyboard();
        if Key::OnOff.is_pressed(raw) {
            let level =
                cortex_m::interrupt::free(|cs| SCREEN.borrow(cs).borrow().as_ref().unwrap().1);
            let exam = crate::settings::get(librecalc_abi::setting::EXAM_MODE) == 1;
            let backlight = n0120_hardware::standby(exam, level);
            cortex_m::interrupt::free(|cs| {
                SCREEN
                    .borrow(cs)
                    .replace(Some((backlight, level, Some(micros() + SCREEN_TIMEOUT))));
            });
            raw = n0120_hardware::read_keyboard();
        }
        let screen_deadline = screen_deadline(raw != 0);
        let keys = update_keys(raw, owner, next);
        if keys != previous || next.is_some() || micros() >= end {
            return keys;
        }
        cortex_m::interrupt::free(|_| {
            // An OTG interrupt may have updated the computer bit since update_keys.
            if crate::usb::computer() == Key::Computer.is_pressed(keys) {
                wait_for_key_or_deadline(end.min(screen_deadline), raw != 0);
            }
        });
    }
}

fn update_keys(keys: u64, owner: u32, next: &mut Option<usize>) -> u64 {
    let (keys, force_close) = cortex_m::interrupt::free(|cs| {
        let state = STATE.borrow(cs);
        let (previous, mut shift, mut alpha) = state.get();
        let pressed = keys & !previous;
        shift ^= Key::Shift.is_pressed(pressed);
        alpha = (alpha + u8::from(Key::Alpha.is_pressed(pressed))) % 3;
        let shown = keys
            | u64::from(crate::usb::computer()) << Key::Computer as u8
            | u64::from(shift) << Key::ShiftOn as u8
            | u64::from(alpha) << Key::AlphaOn as u8;
        if pressed & !(1 << Key::Shift as u8 | 1 << Key::Alpha as u8) != 0 {
            (shift, alpha) = (false, alpha & 2);
        }
        let force_close = keys & FORCE_CLOSE == FORCE_CLOSE && pressed & FORCE_CLOSE != 0;
        if force_close {
            (shift, alpha) = (false, 0);
        }
        state.set((keys, shift, alpha));
        (shown, force_close)
    });
    if force_close {
        *next = Some(crate::process::exit(owner, Err(Error::EINTR)));
    }
    keys
}
