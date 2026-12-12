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
static SCREEN: Mutex<RefCell<Option<Screen>>> = Mutex::new(RefCell::new(None));

const FORCE_CLOSE: u64 = 1 << Key::Shift as u8 | 1 << Key::Alpha as u8 | 1 << Key::Home as u8;
const DIM_AFTER: u64 = 30_000_000;
const DARK_AFTER: u64 = 60_000_000;
const DIM_LEVEL: u8 = 2;

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Bright,
    Dim,
    Dark,
}

struct Screen {
    backlight: Backlight,
    level: u8,
    active: u64,
    shown: Shown,
}

pub fn set_brightness(level: u32) {
    let level = if level == 0 { 8 } else { level.min(Backlight::MAX_LEVEL.into()) as u8 };
    cortex_m::interrupt::free(|cs| {
        let mut screen = SCREEN.borrow(cs).borrow_mut();
        match screen.as_mut() {
            Some(screen) => {
                screen.backlight.set_level(level);
                (screen.level, screen.active, screen.shown) = (level, micros(), Shown::Bright);
            }
            None => {
                *screen = Some(Screen {
                    backlight: Backlight::new(level),
                    level,
                    active: micros(),
                    shown: Shown::Bright,
                })
            }
        }
    });
}

fn auto_off() -> Option<u64> {
    let minutes = match crate::settings::get(librecalc_abi::setting::AUTO_OFF) {
        0 => 5,
        u32::MAX => return None,
        minutes => u64::from(minutes),
    };
    Some(minutes * 60_000_000)
}

/// Dims and darkens the screen when idle, and lights it up again when a key is down. Returns
/// when it next has to change, and whether `key_held` lit up a dark screen: that press only
/// wakes the calculator.
pub fn screen_deadline(key_held: bool) -> (u64, bool) {
    let now = micros();
    let powered = n0120_hardware::usb_powered();
    cortex_m::interrupt::free(|cs| {
        let mut screen = SCREEN.borrow(cs).borrow_mut();
        let screen = screen.as_mut().unwrap();
        let mut woke = false;
        if key_held || powered {
            woke = key_held && screen.shown == Shown::Dark;
            if screen.shown != Shown::Bright {
                screen.backlight.set_level(screen.level);
                screen.shown = Shown::Bright;
            }
            screen.active = now;
        }
        let idle = now.saturating_sub(screen.active);
        if idle >= DARK_AFTER && screen.shown != Shown::Dark {
            screen.backlight.turn_off();
            screen.shown = Shown::Dark;
        } else if idle >= DIM_AFTER && screen.shown == Shown::Bright {
            screen.backlight.set_level(screen.level.min(DIM_LEVEL));
            screen.shown = Shown::Dim;
        }
        let deadline = match screen.shown {
            Shown::Bright => screen.active + DIM_AFTER,
            Shown::Dim => screen.active + DARK_AFTER,
            Shown::Dark => auto_off().map_or(u64::MAX, |after| screen.active + after),
        };
        (deadline, woke)
    })
}

fn sleepy() -> bool {
    let now = micros();
    let idle = cortex_m::interrupt::free(|cs| {
        let screen = SCREEN.borrow(cs).borrow();
        now.saturating_sub(screen.as_ref().unwrap().active)
    });
    auto_off().is_some_and(|after| idle >= after) && !n0120_hardware::usb_powered()
}

fn sleep() {
    let level = cortex_m::interrupt::free(|cs| SCREEN.borrow(cs).borrow().as_ref().unwrap().level);
    let backlight = n0120_hardware::standby(level);
    cortex_m::interrupt::free(|cs| {
        SCREEN.borrow(cs).replace(Some(Screen {
            backlight,
            level,
            active: micros(),
            shown: Shown::Bright,
        }));
    });
}

pub fn wait_event(owner: u32, next: &mut Option<usize>, previous: u64, timeout_us: u32) -> u64 {
    let end = micros() + u64::from(timeout_us);
    loop {
        let mut raw = n0120_hardware::read_keyboard();
        if Key::OnOff.is_pressed(raw) || raw == 0 && sleepy() {
            sleep();
            raw = n0120_hardware::read_keyboard();
        }
        crate::power::check_battery();
        let (screen_deadline, woke) = screen_deadline(raw != 0);
        if woke {
            // The key that lit the screen up isn't typed.
            while n0120_hardware::read_keyboard() != 0 {}
            raw = 0;
        }
        let keys = update_keys(raw, owner, next);
        if keys != previous || next.is_some() || micros() >= end {
            return keys;
        }
        cortex_m::interrupt::free(|_| {
            // An OTG interrupt may have updated the computer bit since update_keys.
            if crate::usb::computer() == Key::Computer.is_pressed(keys) {
                wait_for_key_or_deadline(end.min(screen_deadline).min(crate::power::next_check()), raw != 0);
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
