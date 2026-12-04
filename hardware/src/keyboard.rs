// SPDX-License-Identifier: GPL-3.0-only

use core::{
    ptr::write_volatile,
    sync::atomic::{AtomicBool, Ordering},
};
use cortex_m::{asm, interrupt, peripheral::NVIC};
use stm32h7::stm32h725::{self, Interrupt};

use crate::{
    flash::detect_pcb_revision,
    mcu::{GPIOA, GPIOC, delay_us, set_field, wait_ready},
    timer::{micros, sleep_until},
};

pub const KEYBOARD_ROWS: [u8; 9] = [1, 0, 2, 3, 6, 7, 8, 10, 15];
static REVISED: AtomicBool = AtomicBool::new(false);

pub(crate) fn keyboard_columns() -> [u8; 6] {
    if REVISED.load(Ordering::Relaxed) {
        [1, 9, 11, 4, 5, 6]
    } else {
        [1, 2, 3, 4, 5, 6]
    }
}

pub fn initialize_keyboard() {
    for pin in KEYBOARD_ROWS.map(u32::from) {
        // Open-drain outputs, released (high) until a scan pulls one row low.
        unsafe { write_volatile((GPIOA + 0x18) as *mut u32, 1 << pin) };
        set_field(GPIOA, 0x04, pin, 1, 1);
        set_field(GPIOA, 0x0C, pin * 2, 2, 0);
        set_field(GPIOA, 0x00, pin * 2, 2, 1);
    }
    let revised = detect_pcb_revision().is_some_and(|revision| revision >= 420);
    REVISED.store(revised, Ordering::Relaxed);
    for pin in keyboard_columns().map(u32::from) {
        set_field(GPIOC, 0x0C, pin * 2, 2, 1);
        set_field(GPIOC, 0x00, pin * 2, 2, 0);
    }
    if revised {
        return;
    }

    let rcc = unsafe { &*stm32h725::RCC::ptr() };
    let syscfg = unsafe { &*stm32h725::SYSCFG::ptr() };
    let adc = unsafe { &*stm32h725::ADC3::ptr() };
    let common = unsafe { &*stm32h725::ADC3_COMMON::ptr() };
    let reference = unsafe { &*stm32h725::VREFBUF::ptr() };
    rcc.apb4enr()
        .modify(|_, w| w.syscfgen().enabled().vrefen().enabled());
    rcc.ahb4enr().modify(|_, w| w.adc3en().enabled());
    let _ = rcc.ahb4enr().read().bits();
    // PC2_C/PC3_C are the legacy analog columns; disconnect the digital pads.
    syscfg
        .pmcr()
        .modify(|_, w| w.pc2so().set_bit().pc3so().set_bit());
    if adc.cr().read().adstart().bit() {
        adc.cr().modify(|_, w| w.adstp().set_bit());
        wait_ready("keyboard ADC stop", || !adc.cr().read().adstart().bit());
    }
    if adc.cr().read().aden().bit() {
        adc.cr().modify(|_, w| w.addis().set_bit());
        wait_ready("keyboard ADC disable", || !adc.cr().read().aden().bit());
    }
    // Use the same fixed 4 MHz CSI clock as the battery ADC.
    rcc.cr().modify(|_, w| w.csion().set_bit());
    wait_ready("keyboard ADC clock", || rcc.cr().read().csirdy().bit());
    rcc.d1ccipr().modify(|_, w| w.ckpersel().csi());
    rcc.d3ccipr().modify(|_, w| w.adcsel().per());
    common.ccr().write(|w| unsafe { w.bits(0) });
    reference
        .csr()
        .write(|w| unsafe { w.envr().set_bit().hiz().clear_bit().vrs().bits(0) });
    wait_ready("keyboard voltage reference", || {
        reference.csr().read().vrr().bit()
    });
    adc.cr()
        .modify(|_, w| w.deeppwd().clear_bit().advregen().set_bit());
    delay_us(20);
    adc.cr()
        .modify(|_, w| w.adcaldif().clear_bit().adcal().set_bit());
    wait_ready("keyboard ADC calibration", || {
        !adc.cr().read().adcal().bit()
    });
    delay_us(1);
    adc.ier().write(|w| unsafe { w.bits(0) });
    adc.cfgr().write(|w| unsafe { w.bits(0) }); // 12-bit, single sequence, software trigger.
    adc.cfgr2().write(|w| unsafe { w.bits(0) });
    adc.sqr1()
        .write(|w| unsafe { w.l().bits(1).sq1().bits(0).sq2().bits(1) });
    adc.smpr1()
        .write(|w| w.smp0().cycles2_5().smp1().cycles2_5());
    adc.isr().write(|w| w.adrdy().clear());
    adc.cr().modify(|_, w| w.aden().set_bit());
    wait_ready("keyboard ADC enable", || adc.isr().read().adrdy().bit());
}

pub fn read_keyboard() -> u64 {
    let rows = unsafe { &*stm32h725::GPIOA::ptr() };
    let columns = unsafe { &*stm32h725::GPIOC::ptr() };
    let pins = keyboard_columns();
    let legacy = !REVISED.load(Ordering::Relaxed);
    let mut keys = 0;

    for (row, pin) in KEYBOARD_ROWS.into_iter().enumerate() {
        rows.bsrr().write(|w| unsafe { w.bits(1 << (pin + 16)) });
        delay_us(100);
        let input = columns.idr().read().bits();
        let mut pressed = 0;
        for (column, pin) in pins.into_iter().enumerate() {
            if input & (1 << pin) == 0 {
                pressed |= 1 << column;
            }
        }
        if legacy {
            let low = read_analog_columns();
            set_field(GPIOA, 0x04, u32::from(pin), 1, 0);
            rows.bsrr().write(|w| unsafe { w.bits(1 << pin) });
            delay_us(5);
            let high = read_analog_columns();
            set_field(GPIOA, 0x04, u32::from(pin), 1, 1);
            pressed &= !0b110;
            for (column, (low, high)) in low.into_iter().zip(high).enumerate() {
                if low < 0x400 && high >= 0xc00 {
                    pressed |= 1 << (column + 1);
                }
            }
        }
        keys |= pressed << (row * pins.len());
        rows.bsrr().write(|w| unsafe { w.bits(1 << pin) });
    }

    keys
}

pub fn wait_for_key_or_deadline(deadline: u64, held: bool) {
    // Legacy analog columns and changes to an already-low column need a matrix scan.
    if held || !REVISED.load(Ordering::Relaxed) {
        sleep_until(deadline.min(micros() + 20_000));
        return;
    }

    const IRQS: [Interrupt; 4] = [
        Interrupt::EXTI1,
        Interrupt::EXTI4,
        Interrupt::EXTI9_5,
        Interrupt::EXTI15_10,
    ];
    let pins = keyboard_columns();
    let column_mask = pins.into_iter().fold(0, |mask, pin| mask | (1 << pin));
    let row_mask = KEYBOARD_ROWS
        .into_iter()
        .fold(0, |mask, pin| mask | (1 << pin));
    let exti = unsafe { &*stm32h725::EXTI::ptr() };
    let rows = unsafe { &*stm32h725::GPIOA::ptr() };
    let columns = unsafe { &*stm32h725::GPIOC::ptr() };
    let syscfg = stm32h725::SYSCFG::ptr() as usize;

    // An enabled pending IRQ wakes WFI under PRIMASK, before any handler can run.
    interrupt::free(|_| {
        for pin in pins.map(u32::from) {
            set_field(syscfg, 0x08 + (pin / 4) as usize * 4, (pin % 4) * 4, 4, 2);
        }
        exti.cpupr1().write(|w| unsafe { w.bits(column_mask) });
        for irq in IRQS {
            NVIC::unpend(irq);
            unsafe { NVIC::unmask(irq) };
        }
        exti.ftsr1()
            .modify(|r, w| unsafe { w.bits(r.bits() | column_mask) });
        exti.cpuimr1()
            .modify(|r, w| unsafe { w.bits(r.bits() | column_mask) });

        // Drive every row low so a press in any row pulls down its column.
        rows.bsrr().write(|w| unsafe { w.bits(row_mask << 16) });
        if columns.idr().read().bits() & column_mask == column_mask
            && exti.cpupr1().read().bits() & column_mask == 0
        {
            sleep_until(deadline);
        }

        exti.cpuimr1()
            .modify(|r, w| unsafe { w.bits(r.bits() & !column_mask) });
        exti.ftsr1()
            .modify(|r, w| unsafe { w.bits(r.bits() & !column_mask) });
        rows.bsrr().write(|w| unsafe { w.bits(row_mask) });
        exti.cpupr1().write(|w| unsafe { w.bits(column_mask) });
        asm::dsb();
        for irq in IRQS {
            NVIC::mask(irq);
            NVIC::unpend(irq);
        }
        asm::dsb();
        asm::isb();
    });
}

fn read_analog_columns() -> [u16; 2] {
    let adc = unsafe { &*stm32h725::ADC3::ptr() };
    adc.isr()
        .write(|w| w.eoc().clear().eos().clear().ovr().clear());
    adc.cr().modify(|_, w| w.adstart().set_bit());
    let mut samples = [0; 2];
    for sample in &mut samples {
        wait_ready("keyboard ADC conversion", || adc.isr().read().eoc().bit());
        *sample = adc.dr().read().rdata().bits();
    }
    wait_ready("keyboard ADC sequence", || adc.isr().read().eos().bit());
    samples
}

macro_rules! keys {
    ($($name:ident = $bit:literal $(=> $typed:expr)?,)*) => {
        #[repr(u8)]
        #[derive(Copy, Clone)]
        pub enum Key {
            $($name = $bit,)*
        }
        pub const CHARACTERS: [[u8; 3]; 64] = {
            let mut table = [[0; 3]; 64];
            $($(table[$bit] = $typed;)?)*
            table
        };
    };
}

keys! {
    Left = 0,
    Up = 1,
    Down = 2,
    Right = 3,
    OK = 4,
    Back = 5,
    Home = 6,
    OnOff = 8,
    Shift = 12,
    Alpha = 13,
    XNT = 14 => [b'x', 0, b':'],
    Var = 15 => [0, 0, b';'],
    Toolbox = 16 => [0, 0, b'"'],
    Backspace = 17 => [0, 0, b'%'],
    Exp = 18 => *b"e[a",
    Ln = 19 => [0, b']', b'b'],
    Log = 20 => [0, b'{', b'c'],
    Imaginary = 21 => *b"i}d",
    Comma = 22 => *b",_e",
    Power = 23 => [b'^', 0, b'f'],
    Sin = 24 => [0, 0, b'g'],
    Cos = 25 => [0, 0, b'h'],
    Tan = 26 => [0, 0, b'i'],
    Pi = 27 => [0, b'=', b'j'],
    Sqrt = 28 => [0, b'<', b'k'],
    Square = 29 => [0, b'>', b'l'],
    Seven = 30 => [b'7', 0, b'm'],
    Eight = 31 => [b'8', 0, b'n'],
    Nine = 32 => [b'9', 0, b'o'],
    LeftParenthesis = 33 => [b'(', 0, b'p'],
    RightParenthesis = 34 => [b')', 0, b'q'],
    Four = 36 => [b'4', 0, b'r'],
    Five = 37 => [b'5', 0, b's'],
    Six = 38 => [b'6', 0, b't'],
    Multiplication = 39 => [b'*', 0, b'u'],
    Division = 40 => [b'/', 0, b'v'],
    One = 42 => [b'1', 0, b'w'],
    Two = 43 => [b'2', 0, b'x'],
    Three = 44 => [b'3', 0, b'y'],
    Plus = 45 => [b'+', 0, b'z'],
    Minus = 46 => [b'-', 0, b' '],
    Zero = 48 => [b'0', 0, b'?'],
    Dot = 49 => [b'.', 0, b'!'],
    EE = 50 => [b'E', 0, 0],
    Ans = 51,
    EXE = 52,
    // the kernel reports SHIFT and ALPHA (once or locked) for the presses in each scan.
    // Computer is held while a computer is connected (in exam mode, it may end the exam).
    Computer = 60,
    ShiftOn = 61,
    AlphaOn = 62,
    AlphaLock = 63,
}

impl Key {
    pub const fn is_pressed(self, state: u64) -> bool {
        state & (1u64 << self as u8) != 0
    }
}

pub fn character(key: u8, shift: bool, alpha: bool) -> Option<char> {
    let typed = CHARACTERS.get(usize::from(key))?;
    let typed = match (shift, alpha) {
        (true, true) => typed[2].to_ascii_uppercase(),
        (false, true) => typed[2],
        (true, false) => typed[1],
        (false, false) => typed[0],
    };
    (typed != 0).then_some(char::from(typed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_mapping_respects_modifiers() {
        assert_eq!(character(Key::One as u8, false, false), Some('1'));
        assert_eq!(character(Key::Sin as u8, false, false), None);
        assert_eq!(character(Key::Sin as u8, false, true), Some('g'));
        assert_eq!(character(Key::Sin as u8, true, true), Some('G'));
        assert_eq!(character(64, false, false), None);
    }


}
