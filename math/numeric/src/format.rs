// SPDX-License-Identifier: GPL-3.0-only
use alloc::{format, string::String};

/// `value` with at most `digits` significant digits (1 to 15), without trailing zeros: `0.25`,
/// `-1234`, `1.5E-7`, `3E12`. Scientific notation below 1E-4 and from 10^digits on. `undef` for
/// NaN, `∞` and `-∞` for infinities.
pub fn format(value: f64, digits: usize) -> String {
    let digits = digits.clamp(1, 15);
    if value.is_nan() {
        return "undef".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "∞".into() } else { "-∞".into() };
    }
    if value == 0.0 {
        return "0".into();
    }
    // Rounded to `digits` first: 9.9999 may become 10.
    let scientific = format!("{:.*e}", digits - 1, value);
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if exponent < -4 || exponent >= digits as i32 {
        let mantissa = trim(mantissa);
        return format!("{mantissa}E{exponent}");
    }
    let decimals = (digits as i32 - 1 - exponent).max(0) as usize;
    trim(&format!("{value:.decimals$}")).into()
}

fn trim(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::format;

    #[test]
    fn formats() {
        assert_eq!(format(0.25, 10), "0.25");
        assert_eq!(format(-1234.0, 10), "-1234");
        assert_eq!(format(1.0 / 3.0, 6), "0.333333");
        assert_eq!(format(2.0 / 3.0, 6), "0.666667");
        assert_eq!(format(1.5e-7, 6), "1.5E-7");
        assert_eq!(format(3e12, 6), "3E12");
        assert_eq!(format(99999.99, 4), "1E5");
        assert_eq!(format(0.0001, 4), "0.0001");
        assert_eq!(format(f64::NAN, 4), "undef");
    }
}
