// SPDX-License-Identifier: GPL-3.0-only
//! The statistics and regressions of a series, apart from the screens: plain functions of the
//! data, so they can be tested on the host.
//!
//! A series is a list of rows `[x, second]`, where a missing value is NaN. One-variable
//! statistics read `second` as the frequency of `x` (missing means 1); regressions read it as y.

use alloc::{vec, vec::Vec};
use librecalc_numeric::solve::linear_system;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Error {
    Empty,
    Frequency,
    NotEnough,
    XPositive,
    YPositive,
}

#[derive(Clone, Copy, Debug)]
pub struct OneVar {
    pub count: f64,
    pub mean: f64,
    pub sum: f64,
    pub squares: f64,
    pub sigma: f64,
    pub sample: f64,
    pub variance: f64,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
}

pub fn weighted(rows: &[[f64; 2]]) -> Result<Vec<(f64, f64)>, Error> {
    let mut pairs = Vec::new();
    for &[x, n] in rows {
        let n = if n.is_nan() { 1.0 } else { n };
        if !x.is_finite() || n == 0.0 {
            continue;
        }
        if !(n > 0.0 && n.is_finite()) {
            return Err(Error::Frequency);
        }
        pairs.push((x, n));
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(pairs)
}

pub fn one_var(rows: &[[f64; 2]]) -> Result<OneVar, Error> {
    let pairs = weighted(rows)?;
    let count: f64 = pairs.iter().map(|p| p.1).sum();
    if pairs.is_empty() || count <= 0.0 {
        return Err(Error::Empty);
    }
    let sum: f64 = pairs.iter().map(|&(x, n)| x * n).sum();
    let squares: f64 = pairs.iter().map(|&(x, n)| x * x * n).sum();
    let mean = sum / count;
    // Around the mean rather than squares / count − mean², which cancels.
    let variance = pairs
        .iter()
        .map(|&(x, n)| (x - mean) * (x - mean) * n)
        .sum::<f64>()
        / count;
    let sample = if count > 1.0 {
        libm::sqrt(variance * count / (count - 1.0))
    } else {
        f64::NAN
    };
    Ok(OneVar {
        count,
        mean,
        sum,
        squares,
        sigma: libm::sqrt(variance),
        sample,
        variance,
        min: pairs[0].0,
        q1: quantile(&pairs, count, 0.25),
        median: median(&pairs, count),
        q3: quantile(&pairs, count, 0.75),
        max: pairs[pairs.len() - 1].0,
    })
}

/// The smallest value with at least `fraction` of the frequency at or below it: the quartiles
/// of the NumWorks, always values of the data.
pub fn quantile(sorted: &[(f64, f64)], count: f64, fraction: f64) -> f64 {
    let (target, slack) = (fraction * count, 1e-9 * count);
    let mut below = 0.0;
    for &(x, n) in sorted {
        below += n;
        if below >= target - slack {
            return x;
        }
    }
    sorted.last().map_or(f64::NAN, |p| p.0)
}

/// The median: the middle value, or the mean of the two middle ones when exactly half of the
/// frequency is at or below one of them.
pub fn median(sorted: &[(f64, f64)], count: f64) -> f64 {
    let (half, slack) = (0.5 * count, 1e-9 * count);
    let mut below = 0.0;
    for (index, &(x, n)) in sorted.iter().enumerate() {
        below += n;
        if below >= half - slack {
            return match sorted.get(index + 1) {
                Some(next) if libm::fabs(below - half) <= slack => 0.5 * (x + next.0),
                _ => x,
            };
        }
    }
    f64::NAN
}

pub fn points(rows: &[[f64; 2]]) -> Vec<(f64, f64)> {
    rows.iter()
        .filter(|row| row[0].is_finite() && row[1].is_finite())
        .map(|row| (row[0], row[1]))
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct TwoVar {
    pub covariance: f64,
    pub r: f64,
}

pub fn two_var(points: &[(f64, f64)]) -> Result<TwoVar, Error> {
    if points.len() < 2 {
        return Err(Error::NotEnough);
    }
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for &(x, y) in points {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx) * (x - mx);
        syy += (y - my) * (y - my);
    }
    Ok(TwoVar {
        covariance: sxy / n,
        r: sxy / libm::sqrt(sxx * syy),
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Model {
    #[default]
    Linear,
    Quadratic,
    Cubic,
    Quartic,
    Exponential,
    Power,
    Logarithmic,
}

impl Model {
    pub const ALL: [Model; 7] = [
        Model::Linear,
        Model::Quadratic,
        Model::Cubic,
        Model::Quartic,
        Model::Exponential,
        Model::Power,
        Model::Logarithmic,
    ];

    pub fn equation(self) -> &'static str {
        match self {
            Model::Linear => "y=ax+b",
            Model::Quadratic => "y=ax²+bx+c",
            Model::Cubic => "y=ax³+bx²+cx+d",
            Model::Quartic => "y=ax^4+bx³+cx²+dx+e",
            Model::Exponential => "y=a·e^(bx)",
            Model::Power => "y=a·x^b",
            Model::Logarithmic => "y=a+b·ln(x)",
        }
    }

    fn degree(self) -> usize {
        match self {
            Model::Quadratic => 2,
            Model::Cubic => 3,
            Model::Quartic => 4,
            _ => 1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Fit {
    pub model: Model,
    pub coefficients: Vec<f64>,
    pub r: Option<f64>,
    pub r2: f64,
}

impl Fit {
    pub fn eval(&self, x: f64) -> f64 {
        let c = &self.coefficients;
        match self.model {
            Model::Linear | Model::Quadratic | Model::Cubic | Model::Quartic => {
                c.iter().fold(0.0, |sum, &k| sum * x + k)
            }
            Model::Exponential => c[0] * libm::exp(c[1] * x),
            Model::Power => c[0] * libm::pow(x, c[1]),
            Model::Logarithmic => c[0] + c[1] * libm::log(x),
        }
    }

    pub fn inverse(&self, y: f64) -> Option<f64> {
        let [a, b] = self.coefficients[..] else {
            return None;
        };
        let x = match self.model {
            Model::Linear => (y - b) / a,
            Model::Exponential => libm::log(y / a) / b,
            Model::Power => libm::pow(y / a, 1.0 / b),
            Model::Logarithmic => libm::exp((y - a) / b),
            _ => return None,
        };
        x.is_finite().then_some(x)
    }

    pub fn invertible(&self) -> bool {
        self.model.degree() == 1
    }
}

fn polynomial(points: &[(f64, f64)], degree: usize) -> Option<Vec<f64>> {
    let size = degree + 1;
    let mut powers = vec![0.0; 2 * degree + 1];
    let mut rhs = vec![0.0; size];
    for &(x, y) in points {
        let mut p = 1.0;
        for (k, power) in powers.iter_mut().enumerate() {
            *power += p;
            if k < size {
                rhs[k] += y * p;
            }
            p *= x;
        }
    }
    let matrix: Vec<Vec<f64>> = (0..size).map(|i| powers[i..i + size].to_vec()).collect();
    linear_system(&matrix, &rhs)
}

/// Fits `model` to `points` by least squares. Exponential, power and logarithmic models are
/// fitted on ln y and ln x, as the NumWorks does.
pub fn fit(model: Model, points: &[(f64, f64)]) -> Result<Fit, Error> {
    if points.is_empty() {
        return Err(Error::Empty);
    }
    let needs_x = matches!(model, Model::Power | Model::Logarithmic);
    let needs_y = matches!(model, Model::Power | Model::Exponential);
    if needs_x && points.iter().any(|p| p.0 <= 0.0) {
        return Err(Error::XPositive);
    }
    if needs_y && points.iter().any(|p| p.1 <= 0.0) {
        return Err(Error::YPositive);
    }
    let mut distinct: Vec<f64> = points.iter().map(|p| p.0).collect();
    distinct.sort_by(f64::total_cmp);
    distinct.dedup();
    if distinct.len() <= model.degree() {
        return Err(Error::NotEnough);
    }
    let transformed: Vec<(f64, f64)> = points
        .iter()
        .map(|&(x, y)| match model {
            Model::Exponential => (x, libm::log(y)),
            Model::Power => (libm::log(x), libm::log(y)),
            Model::Logarithmic => (libm::log(x), y),
            _ => (x, y),
        })
        .collect();
    let solved = polynomial(&transformed, model.degree()).ok_or(Error::NotEnough)?;
    let coefficients = match model {
        Model::Exponential | Model::Power => vec![libm::exp(solved[0]), solved[1]],
        Model::Logarithmic => solved,
        _ => solved.into_iter().rev().collect(),
    };
    let mut fit = Fit {
        model,
        coefficients,
        r: None,
        r2: f64::NAN,
    };
    if model == Model::Linear {
        let r = two_var(points).map_or(f64::NAN, |t| t.r);
        (fit.r, fit.r2) = (Some(r), r * r);
    } else {
        let mean = points.iter().map(|p| p.1).sum::<f64>() / points.len() as f64;
        let total: f64 = points.iter().map(|p| (p.1 - mean) * (p.1 - mean)).sum();
        let residual: f64 = points
            .iter()
            .map(|&(x, y)| (y - fit.eval(x)) * (y - fit.eval(x)))
            .sum();
        fit.r2 = 1.0 - residual / total;
    }
    Ok(fit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        libm::fabs(a - b) <= 1e-9 * (1.0 + libm::fabs(b))
    }

    #[test]
    fn quartiles() {
        let rows: Vec<[f64; 2]> = (1..=8).map(|x| [x as f64, f64::NAN]).collect();
        let s = one_var(&rows).unwrap();
        assert!(close(s.q1, 2.0) && close(s.median, 4.5) && close(s.q3, 6.0));
        let rows = [[1.0, 3.0], [2.0, 1.0], [5.0, 4.0]];
        let s = one_var(&rows).unwrap();
        assert!(
            close(s.count, 8.0) && close(s.median, 3.5) && close(s.q1, 1.0) && close(s.q3, 5.0)
        );
    }

    #[test]
    fn fits() {
        let line: Vec<(f64, f64)> = (0..5).map(|x| (x as f64, 2.0 * x as f64 + 1.0)).collect();
        let f = fit(Model::Linear, &line).unwrap();
        assert!(close(f.coefficients[0], 2.0) && close(f.coefficients[1], 1.0) && close(f.r2, 1.0));
        let growth: Vec<(f64, f64)> = (0..5)
            .map(|x| (x as f64, 3.0 * libm::exp(0.5 * x as f64)))
            .collect();
        let f = fit(Model::Exponential, &growth).unwrap();
        assert!(close(f.coefficients[0], 3.0) && close(f.coefficients[1], 0.5));
        assert_eq!(fit(Model::Power, &line).unwrap_err(), Error::XPositive);
    }
}
