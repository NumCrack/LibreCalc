// SPDX-License-Identifier: GPL-3.0-only

use alloc::{vec, vec::Vec};

pub fn roots(f: &mut dyn FnMut(f64) -> f64, a: f64, b: f64, samples: usize, limit: usize) -> Vec<f64> {
    let samples = samples.max(2);
    let step = (b - a) / samples as f64;
    let mut found = Vec::new();
    let (mut x0, mut y0) = (a, f(a));
    if y0 == 0.0 {
        found.push(a);
    }
    for i in 1..=samples {
        if found.len() >= limit {
            break;
        }
        let x1 = if i == samples { b } else { a + step * i as f64 };
        let y1 = f(x1);
        if y1 == 0.0 {
            found.push(x1);
        } else if y0.is_finite() && y1.is_finite() && y0 != 0.0 && (y0 < 0.0) != (y1 < 0.0) {
            let root = bisect(f, x0, x1, y0);
            // A sign change across a pole (1/x at 0) isn't a root.
            let y = f(root);
            if y.is_finite() && libm::fabs(y) <= 1e-6 * (1.0 + libm::fabs(y0).min(libm::fabs(y1))) {
                found.push(root);
            }
        }
        (x0, y0) = (x1, y1);
    }
    found.dedup_by(|a, b| libm::fabs(*a - *b) <= libm::fabs(step) * 1e-3);
    found
}

pub fn bisect(f: &mut dyn FnMut(f64) -> f64, mut a: f64, mut b: f64, mut fa: f64) -> f64 {
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if m <= a.min(b) || m >= a.max(b) {
            break;
        }
        let fm = f(m);
        if fm == 0.0 {
            return m;
        }
        if (fm < 0.0) == (fa < 0.0) {
            (a, fa) = (m, fm);
        } else {
            b = m;
        }
    }
    0.5 * (a + b)
}

pub fn extrema(
    f: &mut dyn FnMut(f64) -> f64,
    a: f64,
    b: f64,
    samples: usize,
    maximum: bool,
    limit: usize,
) -> Vec<(f64, f64)> {
    let sign = if maximum { -1.0 } else { 1.0 };
    let mut g = |x: f64| sign * f(x);
    let samples = samples.max(3);
    let step = (b - a) / samples as f64;
    let ys: Vec<f64> = (0..=samples).map(|i| g(a + step * i as f64)).collect();
    let mut found = Vec::new();
    for i in 1..samples {
        if found.len() >= limit {
            break;
        }
        let (l, m, r) = (ys[i - 1], ys[i], ys[i + 1]);
        if l.is_finite() && m.is_finite() && r.is_finite() && m <= l && m < r {
            let x = golden(&mut g, a + step * (i - 1) as f64, a + step * (i + 1) as f64);
            let y = g(x);
            // A pole's edge isn't an extremum.
            if y.is_finite() && y <= m + 1e-9 * (1.0 + libm::fabs(m)) {
                found.push((x, sign * y));
            }
        }
    }
    found
}

pub fn golden(f: &mut dyn FnMut(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    const R: f64 = 0.618_033_988_749_894_8;
    let (mut c, mut d) = (b - R * (b - a), a + R * (b - a));
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..100 {
        if libm::fabs(b - a) <= 1e-12 * (1.0 + libm::fabs(a) + libm::fabs(b)) {
            break;
        }
        if fc < fd {
            (b, d, fd) = (d, c, fc);
            c = b - R * (b - a);
            fc = f(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + R * (b - a);
            fd = f(d);
        }
    }
    0.5 * (a + b)
}

pub fn integral(f: &mut dyn FnMut(f64) -> f64, a: f64, b: f64) -> f64 {
    if a == b {
        return 0.0;
    }
    let (fa, fb, m) = (f(a), f(b), 0.5 * (a + b));
    let fm = f(m);
    let whole = (b - a) / 6.0 * (fa + 4.0 * fm + fb);
    simpson(f, a, b, fa, fm, fb, whole, 1e-10, 40)
}

#[allow(clippy::too_many_arguments)]
fn simpson(
    f: &mut dyn FnMut(f64) -> f64,
    a: f64,
    b: f64,
    fa: f64,
    fm: f64,
    fb: f64,
    whole: f64,
    tolerance: f64,
    depth: u32,
) -> f64 {
    let m = 0.5 * (a + b);
    let (lm, rm) = (0.5 * (a + m), 0.5 * (m + b));
    let (flm, frm) = (f(lm), f(rm));
    let left = (m - a) / 6.0 * (fa + 4.0 * flm + fm);
    let right = (b - m) / 6.0 * (fm + 4.0 * frm + fb);
    let sum = left + right;
    if !sum.is_finite() {
        return f64::NAN;
    }
    if depth == 0 || libm::fabs(sum - whole) <= 15.0 * tolerance {
        return sum + (sum - whole) / 15.0;
    }
    simpson(f, a, m, fa, flm, fm, left, tolerance / 2.0, depth - 1)
        + simpson(f, m, b, fm, frm, fb, right, tolerance / 2.0, depth - 1)
}

pub fn derivative(f: &mut dyn FnMut(f64) -> f64, x: f64) -> f64 {
    let h = 1e-5 * (1.0 + libm::fabs(x));
    (f(x + h) - f(x - h)) / (2.0 * h)
}

/// Solves `matrix` · x = `rhs` (`matrix` is n rows of n numbers) by Gaussian elimination with
/// partial pivoting. None if it is singular.
pub fn linear_system(matrix: &[Vec<f64>], rhs: &[f64]) -> Option<Vec<f64>> {
    let n = rhs.len();
    if matrix.len() != n || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut a: Vec<Vec<f64>> = matrix
        .iter()
        .zip(rhs)
        .map(|(row, &b)| row.iter().copied().chain([b]).collect())
        .collect();
    let scale = a.iter().flatten().fold(0.0f64, |m, &v| m.max(libm::fabs(v))).max(1e-300);
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| libm::fabs(a[i][col]).total_cmp(&libm::fabs(a[j][col])))?;
        if libm::fabs(a[pivot][col]) <= 1e-12 * scale {
            return None;
        }
        a.swap(col, pivot);
        for row in col + 1..n {
            let factor = a[row][col] / a[col][col];
            for k in col..=n {
                a[row][k] -= factor * a[col][k];
            }
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let sum: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
        x[row] = (a[row][n] - sum) / a[row][row];
    }
    Some(x)
}

/// The real roots of the polynomial with these `coefficients` (constant first), sorted. Exact
/// formulas up to degree 2, then the roots between the roots of the derivative.
pub fn polynomial_roots(coefficients: &[f64]) -> Vec<f64> {
    let mut c: Vec<f64> = coefficients.to_vec();
    while c.last() == Some(&0.0) {
        c.pop();
    }
    match c.len() {
        0 | 1 => Vec::new(),
        2 => vec![-c[0] / c[1]],
        3 => {
            let (a, b, k) = (c[2], c[1], c[0]);
            let delta = b * b - 4.0 * a * k;
            if delta < 0.0 {
                Vec::new()
            } else if delta == 0.0 {
                vec![-b / (2.0 * a)]
            } else {
                // Without cancellation: q has the sign of b.
                let q = -0.5 * (b + libm::copysign(libm::sqrt(delta), b));
                let mut roots = vec![q / a, k / q];
                roots.sort_by(f64::total_cmp);
                roots
            }
        }
        _ => {
            let eval = |x: f64| c.iter().rev().fold(0.0, |sum, &k| sum * x + k);
            let derivative: Vec<f64> = c.iter().enumerate().skip(1).map(|(k, &v)| v * k as f64).collect();
            // Every real root is within the Cauchy bound.
            let bound = 1.0 + c[..c.len() - 1].iter().fold(0.0f64, |m, &k| m.max(libm::fabs(k / c[c.len() - 1])));
            let mut points = vec![-bound];
            points.extend(polynomial_roots(&derivative).into_iter().filter(|x| x.abs() < bound));
            points.push(bound);
            let mut roots = Vec::new();
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (fa, fb) = (eval(a), eval(b));
                let tiny = 1e-12 * (1.0 + libm::fabs(fa) + libm::fabs(fb));
                if libm::fabs(fa) <= tiny {
                    roots.push(a);
                } else if (fa < 0.0) != (fb < 0.0) {
                    roots.push(bisect(&mut |x| eval(x), a, b, fa));
                }
            }
            if libm::fabs(eval(bound)) <= 1e-12 {
                roots.push(bound);
            }
            roots.dedup_by(|a, b| libm::fabs(*a - *b) <= 1e-9 * (1.0 + libm::fabs(*a)));
            roots
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-7 * b.abs().max(1.0)
    }

    #[test]
    fn finds_roots_and_extrema() {
        let r = roots(&mut |x| x * x - 2.0, -3.0, 3.0, 100, 10);
        assert_eq!(r.len(), 2);
        assert!(close(r[0], -2f64.sqrt()) && close(r[1], 2f64.sqrt()));
        assert!(roots(&mut |x| 1.0 / x, -1.0, 1.0, 101, 10).is_empty());
        let m = extrema(&mut |x| (x - 1.0) * (x - 1.0) + 3.0, -5.0, 5.0, 50, false, 5);
        assert!(m.len() == 1 && close(m[0].0, 1.0) && close(m[0].1, 3.0));
        let m = extrema(&mut |x: f64| x.sin(), 0.0, 6.0, 60, true, 5);
        assert!(m.len() == 1 && close(m[0].0, core::f64::consts::FRAC_PI_2));
    }

    #[test]
    fn integrates() {
        assert!(close(integral(&mut |x| x * x, 0.0, 3.0), 9.0));
        assert!(close(integral(&mut |x: f64| x.sin(), 0.0, core::f64::consts::PI), 2.0));
        assert!(close(derivative(&mut |x| x * x * x, 2.0), 12.0));
    }

    #[test]
    fn solves() {
        let x = linear_system(&[vec![2.0, 1.0], vec![1.0, -1.0]], &[5.0, 1.0]).unwrap();
        assert!(close(x[0], 2.0) && close(x[1], 1.0));
        assert!(linear_system(&[vec![1.0, 2.0], vec![2.0, 4.0]], &[1.0, 2.0]).is_none());
        let r = polynomial_roots(&[-6.0, 11.0, -6.0, 1.0]);
        assert!(r.len() == 3 && close(r[0], 1.0) && close(r[1], 2.0) && close(r[2], 3.0));
        let r = polynomial_roots(&[2.0, -3.0, 1.0]);
        assert!(r.len() == 2 && close(r[0], 1.0) && close(r[1], 2.0));
        assert!(polynomial_roots(&[1.0, 0.0, 1.0]).is_empty());
        let r = polynomial_roots(&[0.0, 0.0, 0.0, 0.0, 1.0]);
        assert!(r.len() == 1 && r[0].abs() < 1e-6);
    }
}
