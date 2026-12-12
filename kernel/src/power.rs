// SPDX-License-Identifier: GPL-3.0-only
//! Turns the calculator off before its battery runs flat: below about 3.5 V the voltage
//! collapses, and a brown-out in the middle of a flash write could corrupt saved data.
use core::{cell::Cell, fmt::Write};
use cortex_m::interrupt::Mutex;
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::{DrawTarget, Point, RgbColor, Size},
    primitives::Rectangle,
};
use n0120_hardware::{Console, Display, micros};

const CRITICAL_VOLTS: f32 = 3.5;
/// The voltage dips under load: it has to stay low for this many checks, a second apart.
const LOW_CHECKS: u8 = 10;
const CHECK_EVERY: u64 = 1_000_000;

/// (when to check next, how many checks in a row found it low)
static CHECK: Mutex<Cell<(u64, u8)>> = Mutex::new(Cell::new((0, 0)));

pub fn next_check() -> u64 {
    cortex_m::interrupt::free(|cs| CHECK.borrow(cs).get().0)
}

pub fn check_battery() {
    let now = micros();
    let (next, low) = cortex_m::interrupt::free(|cs| CHECK.borrow(cs).get());
    if now < next {
        return;
    }
    let empty = !n0120_hardware::battery_is_charging()
        && !n0120_hardware::usb_powered()
        && n0120_hardware::battery_voltage().is_ok_and(|volts| volts < CRITICAL_VOLTS);
    let low = if empty { low + 1 } else { 0 };
    cortex_m::interrupt::free(|cs| CHECK.borrow(cs).set((now + CHECK_EVERY, low)));
    if low >= LOW_CHECKS {
        shut_down();
    }
}

fn shut_down() -> ! {
    let mut display = Display::new();
    display.clear(Rgb565::BLACK).unwrap();
    let area = Rectangle::new(Point::new(16, 100), Size::new(288, 40));
    let mut console = Console::new(&mut display, area, Rgb565::WHITE, Rgb565::BLACK);
    let _ = writeln!(console, "Battery empty: shutting down.");
    let _ = writeln!(console, "Charge the calculator.");
    let end = micros() + 3_000_000;
    while micros() < end {}
    n0120_hardware::power_off()
}
