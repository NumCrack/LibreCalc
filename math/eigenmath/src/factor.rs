// SPDX-License-Identifier: GPL-3.0-only
//! factor(p, x) for a polynomial with rational coefficients, which this Eigenmath version
//! can't do: the content, the rational linear factors with their multiplicity, and what is
//! left, which has no rational root. `2x^3 + 3x^2 - 3x - 2` gives `(x - 1)(x + 2)(2x + 1)`.
//!
//! Eigenmath gives the coefficients and the rational roots (`roots` finds them by the rational
//! root theorem); the division by each root, exact, is done here: Eigenmath's `simplify` runs
//! out of memory on it.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Higher degrees are refused.
pub const MAX_DEGREE: usize = 12;

/// numerator, denominator > 0.
pub type Ratio = (i128, i128);

fn gcd(mut a: i128, mut b: i128) -> i128 {
    (a, b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn reduced((n, d): Ratio) -> Option<Ratio> {
    if d == 0 {
        return None;
    }
    let g = gcd(n, d).max(1);
    let sign = if d < 0 { -1 } else { 1 };
    Some((sign * n / g, sign * d / g))
}

/// Eigenmath code that prints `(c0, c1, ..., c12, r)`: the coefficients of `p` (Eigenmath's
/// syntax) in `x`, constant first, then its derivative of order 13, which is 0 for a polynomial
/// of degree 12 or less.
pub fn coefficients_script(p: &str, x: &str) -> String {
    let mut script = format!("lcfactor = ({p})\n(eval(lcfactor,{x},0)");
    let mut factorial: u64 = 1;
    for k in 1..=MAX_DEGREE as u64 {
        factorial *= k;
        script.push_str(&format!(",eval(d(lcfactor,{x},{k}),{x},0)/{factorial}"));
    }
    script.push_str(&format!(",d(lcfactor,{x},{}))", MAX_DEGREE + 1));
    script
}

/// `-3/4`, `5`.
pub fn parse_ratio(text: &str) -> Option<Ratio> {
    let text = text.trim();
    let (n, d) = text.split_once('/').unwrap_or((text, "1"));
    let digits = |s: &str| {
        let s = s.strip_prefix('-').unwrap_or(s);
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
    };
    if !digits(n) || !digits(d) {
        return None;
    }
    reduced((n.parse().ok()?, d.parse().ok()?))
}

/// `(a,b,c)` or a single `a`, as Eigenmath prints a list, into numbers. None if one isn't
/// rational.
pub fn parse_ratios(text: &str) -> Option<Vec<Ratio>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(Vec::new());
    }
    let inner = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(text);
    inner.split(',').map(parse_ratio).collect()
}

/// The quotient of `p` (integers, constant first) by `b x - a`, if it divides `p` exactly.
fn divide(p: &[i128], a: i128, b: i128) -> Option<Vec<i128>> {
    let n = p.len() - 1;
    let mut q = alloc::vec![0i128; n];
    let mut carry = p[n];
    for k in (1..=n).rev() {
        if carry % b != 0 {
            return None;
        }
        q[k - 1] = carry / b;
        carry = p[k - 1].checked_add(a.checked_mul(q[k - 1])?)?;
    }
    // The constant term: -a q0 = p0.
    (carry == 0).then_some(q)
}

/// `2x^3 - x + 5`.
fn polynomial(p: &[i128], x: &str) -> String {
    let mut out = String::new();
    for (power, &c) in p.iter().enumerate().rev() {
        if c == 0 {
            continue;
        }
        if out.is_empty() {
            if c < 0 {
                out.push('-');
            }
        } else {
            out.push_str(if c < 0 { " - " } else { " + " });
        }
        if c.abs() != 1 || power == 0 {
            out.push_str(&c.abs().to_string());
        }
        match power {
            0 => {}
            1 => out.push_str(x),
            _ => out.push_str(&format!("{x}^{power}")),
        }
    }
    out
}

/// `coefficients` (constant first) as a product, in Calcul's notation. `roots` are the rational
/// roots. None when the numbers get too large.
pub fn factor(coefficients: &[Ratio], roots: &[Ratio], x: &str) -> Option<String> {
    let degree = match coefficients.iter().rposition(|&(n, _)| n != 0) {
        Some(degree) => degree,
        None => return Some("0".to_string()),
    };
    let coefficients = &coefficients[..=degree];
    if degree == 0 {
        let (n, d) = coefficients[0];
        return Some(if d == 1 { n.to_string() } else { format!("{n}/{d}") });
    }

    // p = content · primitive, the primitive polynomial with integer coefficients and a
    // positive leading one.
    let mut denominator: i128 = 1;
    for &(_, d) in coefficients {
        denominator = (denominator / gcd(denominator, d)).checked_mul(d)?;
    }
    let mut integers = Vec::with_capacity(coefficients.len());
    for &(n, d) in coefficients {
        integers.push(n.checked_mul(denominator / d)?);
    }
    let mut content = integers.iter().fold(0, |g, &c| gcd(g, c));
    if integers[degree] < 0 {
        content = -content;
    }
    let mut primitive: Vec<i128> = integers.iter().map(|c| c / content).collect();
    let content = reduced((content, denominator))?;

    // (b x - a)^m for each root a/b. Gauss's lemma: dividing a primitive polynomial by a
    // primitive one leaves integer coefficients.
    let mut factors: Vec<(String, bool, u32)> = Vec::new(); // text, needs parentheses, power
    for &(a, b) in roots {
        let mut power = 0;
        while primitive.len() > 1 && let Some(quotient) = divide(&primitive, a, b) {
            primitive = quotient;
            power += 1;
        }
        if power > 0 {
            let linear = polynomial(&[-a, b], x);
            factors.push((linear, a != 0 || b != 1, power));
        }
    }
    if primitive.len() > 1 {
        factors.push((polynomial(&primitive, x), true, 1));
    }

    let mut out = match content {
        (1, 1) => String::new(),
        (-1, 1) => "-".to_string(),
        (n, 1) => n.to_string(),
        (n, d) => format!("{n}/{d}·"),
    };
    if factors.len() == 1 && factors[0].2 == 1 && content == (1, 1) {
        return Some(factors.remove(0).0);
    }
    for (text, parentheses, power) in factors {
        if parentheses {
            out.push_str(&format!("({text})"));
        } else {
            out.push_str(&text);
        }
        if power > 1 {
            out.push_str(&format!("^{power}"));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ints(c: &[i128]) -> Vec<Ratio> {
        c.iter().map(|&n| (n, 1)).collect()
    }

    #[test]
    fn factors() {
        // 2x^3 + 3x^2 - 3x - 2 = (x - 1)(x + 2)(2x + 1)
        assert_eq!(
            factor(&ints(&[-2, -3, 3, 2]), &[(-2, 1), (-1, 2), (1, 1)], "x").unwrap(),
            "(x + 2)(2x + 1)(x - 1)"
        );
        // x^3 - x^2 = x^2(x - 1)
        assert_eq!(factor(&ints(&[0, 0, -1, 1]), &[(0, 1), (1, 1)], "x").unwrap(), "x^2(x - 1)");
        // -x^2 + 1
        assert_eq!(factor(&ints(&[1, 0, -1]), &[(-1, 1), (1, 1)], "x").unwrap(), "-(x + 1)(x - 1)");
        // 2x^2 + 2
        assert_eq!(factor(&ints(&[2, 0, 2]), &[], "x").unwrap(), "2(x^2 + 1)");
        // x^2 + 1
        assert_eq!(factor(&ints(&[1, 0, 1]), &[], "x").unwrap(), "x^2 + 1");
        // x^2/2 - 1/2
        assert_eq!(
            factor(&[(-1, 2), (0, 1), (1, 2)], &[(-1, 1), (1, 1)], "x").unwrap(),
            "1/2·(x + 1)(x - 1)"
        );
        // (x^2 - 2)(x - 3) = x^3 - 3x^2 - 2x + 6
        assert_eq!(factor(&ints(&[6, -2, -3, 1]), &[(3, 1)], "t").unwrap(), "(t - 3)(t^2 - 2)");
        assert_eq!(factor(&ints(&[4]), &[], "x").unwrap(), "4");
        assert_eq!(factor(&ints(&[0, 0]), &[], "x").unwrap(), "0");
        assert_eq!(factor(&ints(&[0, 3]), &[(0, 1)], "x").unwrap(), "3x");
    }

    #[test]
    fn parses() {
        assert_eq!(parse_ratios("(-1/2,0,3)"), Some(alloc::vec![(-1, 2), (0, 1), (3, 1)]));
        assert_eq!(parse_ratios("3"), Some(alloc::vec![(3, 1)]));
        assert_eq!(parse_ratios(""), Some(alloc::vec![]));
        assert_eq!(parse_ratios("(a,1)"), None);
        assert_eq!(parse_ratios("0.5"), None);
    }
}
