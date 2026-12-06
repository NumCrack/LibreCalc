// SPDX-License-Identifier: GPL-3.0-only

// Registres PWR, RCC et RTC du STM32H725
const PWR_CR1: *mut u32 = 0x5802_4800 as *mut u32;
const RCC_CSR: *mut u32 = 0x5802_4474 as *mut u32;
const RCC_BDCR: *mut u32 = 0x5802_4470 as *mut u32;
const RCC_APB4ENR: *mut u32 = 0x5802_44F4 as *mut u32;

const RTC_TR: *mut u32 = 0x5800_4000 as *mut u32;
const RTC_DR: *mut u32 = 0x5800_4004 as *mut u32;
const RTC_CR: *mut u32 = 0x5800_4008 as *mut u32;
const RTC_ISR: *mut u32 = 0x5800_400C as *mut u32;
const RTC_PRER: *mut u32 = 0x5800_4010 as *mut u32;
const RTC_WPR: *mut u32 = 0x5800_4024 as *mut u32;

// Estimated from a loss of 4 seconds over 1200 real seconds.
// Adjust after a longer comparison against an external clock.
const LSI_HZ: u32 = 31_893;

// Prefer the largest asynchronous divider among equally accurate choices.
fn rtc_prescaler(hz: u32) -> u32 {
    let mut best = 0;
    let mut best_error = u32::MAX;
    for a in 1u32..=128 {
        let s = ((hz + a / 2) / a).clamp(1, 32768);
        let error = (a * s).abs_diff(hz);
        if error <= best_error {
            best_error = error;
            best = ((a - 1) << 16) | (s - 1);
        }
    }
    best
}

fn to_bcd(val: u32) -> u32 {
    ((val / 10) << 4) | (val % 10)
}

fn from_bcd(bcd: u32) -> u32 {
    ((bcd >> 4) & 0x0F) * 10 + (bcd & 0x0F)
}

/// Starts the RTC, using `initial_time` only if the calendar was lost.
pub fn initialize_rtc(initial_time: u32) {
    unsafe {
        // 1. Déverrouiller l'accès au domaine Backup (PWR_CR1.DBP = bit 8)
        let cr1 = PWR_CR1.read_volatile();
        PWR_CR1.write_volatile(cr1 | (1 << 8));
        while (PWR_CR1.read_volatile() & (1 << 8)) == 0 {}

        RCC_APB4ENR.write_volatile(RCC_APB4ENR.read_volatile() | (1 << 16));
        let _ = RCC_APB4ENR.read_volatile();

        // 2. Activer l'oscillateur interne LSI (32 kHz) : RCC_CSR.LSION = bit 0
        let csr = RCC_CSR.read_volatile();
        RCC_CSR.write_volatile(csr | 1);
        while (RCC_CSR.read_volatile() & (1 << 1)) == 0 {} // Attendre LSIRDY (bit 1)

        // 3. Sélectionner LSI comme source RTC (RTCSEL = 0b10 aux bits 8..9) et activer RTC (bit 15)
        let bdcr = RCC_BDCR.read_volatile();
        if (bdcr & (1 << 15)) == 0 {
            let clean = bdcr & !(0b11 << 8);
            RCC_BDCR.write_volatile(clean | (0b10 << 8) | (1 << 15));
        }

        RTC_WPR.write_volatile(0xCA);
        RTC_WPR.write_volatile(0x53);

        let initialized = RTC_ISR.read_volatile() & (1 << 4) != 0;
        let source_is_lsi = RCC_BDCR.read_volatile() & (3 << 8) == (2 << 8);
        let prer = rtc_prescaler(LSI_HZ);
        let update = source_is_lsi && (RTC_PRER.read_volatile() & 0x007F_7FFF) != prer;

        if !initialized || update {
            RTC_ISR.write_volatile(RTC_ISR.read_volatile() | (1 << 7));
            while RTC_ISR.read_volatile() & (1 << 6) == 0 {}

            if source_is_lsi {
                // Write synchronous and asynchronous fields separately.
                RTC_PRER.write_volatile(prer & 0x7FFF);
                RTC_PRER.write_volatile(prer);
            }
            if !initialized {
                let h = to_bcd(((initial_time >> 16) & 0xFF).min(23));
                let m = to_bcd(((initial_time >> 8) & 0xFF).min(59));
                let s = to_bcd((initial_time & 0xFF).min(59));
                RTC_TR.write_volatile((h << 16) | (m << 8) | s);
                RTC_DR.write_volatile(0x0026_2101);
            }
            RTC_ISR.write_volatile(RTC_ISR.read_volatile() & !(1 << 7));
        }

        RTC_ISR.write_volatile(RTC_ISR.read_volatile() & !(1 << 5)); // RSF = 0
        if (RTC_CR.read_volatile() & (1 << 5)) == 0 {
            // BYPSHAD = 0
            while (RTC_ISR.read_volatile() & (1 << 5)) == 0 {}
        }
        RTC_WPR.write_volatile(0xFF);
    }
}

/// Renvoie l'heure encodée : (heures << 16) | (minutes << 8) | secondes
pub fn get_time() -> u32 {
    unsafe {
        let tr = RTC_TR.read_volatile();
        let _ = RTC_DR.read_volatile(); // Déverrouille les registres shadow
        let hours = from_bcd((tr >> 16) & 0x3F);
        let minutes = from_bcd((tr >> 8) & 0x7F);
        let seconds = from_bcd(tr & 0x7F);
        (hours << 16) | (minutes << 8) | seconds
    }
}

pub fn set_time(hours: u32, minutes: u32, seconds: u32) {
    let h = hours.min(23);
    let m = minutes.min(59);
    let s = seconds.min(59);
    let tr = (to_bcd(h) << 16) | (to_bcd(m) << 8) | to_bcd(s);

    unsafe {
        RTC_WPR.write_volatile(0xCA);
        RTC_WPR.write_volatile(0x53);

        RTC_ISR.write_volatile(RTC_ISR.read_volatile() | (1 << 7));
        while (RTC_ISR.read_volatile() & (1 << 6)) == 0 {}

        RTC_TR.write_volatile(tr);

        RTC_ISR.write_volatile(RTC_ISR.read_volatile() & !((1 << 7) | (1 << 5)));
        if (RTC_CR.read_volatile() & (1 << 5)) == 0 {
            // BYPSHAD = 0
            while (RTC_ISR.read_volatile() & (1 << 5)) == 0 {}
        }
        RTC_WPR.write_volatile(0xFF);
    }
}
