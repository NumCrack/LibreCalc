// SPDX-License-Identifier: GPL-3.0-only
//! [Eigenmath](https://github.com/georgeweigt/eigenmath) (BSD-2-Clause, vendor/eigenmath),
//! the computer algebra system used by LibreCalc.
//!
//! Eigenmath keeps global state, so it is linked into each app that uses it.
//!
//! It allocates about 75 KiB on its first evaluation, then up to 128 KiB of expressions
//! (vendor/eigenmath/port.h).
#![no_std]

extern crate alloc;

mod factor;
mod libc;
mod syntax;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicPtr, AtomicU8, Ordering};
use librecalc_math::{AngleMode, MathErr};

pub use syntax::{from_eigenmath, has_variables};

unsafe extern "C" {
    /// vendor/eigenmath/port.c
    fn eigenmath_eval(
        input: *mut u8,
        out: *mut u8,
        out_size: usize,
        stack: *mut u8,
        stack_size: usize,
        out_length: *mut usize,
    ) -> i32;
}

const PORT_OK: i32 = 0;
const PORT_OUT_OF_MEMORY: i32 = 2;
const PORT_TOO_LONG: i32 = 3;

/// Eigenmath recurses deeply, so it runs on its own stack instead of the app's 32 KiB.
const STACK_SIZE: usize = 40 * 1024;
static STACK: AtomicPtr<u8> = AtomicPtr::new(core::ptr::null_mut());

static ANGLE: AtomicU8 = AtomicU8::new(AngleMode::Rad as u8);

/// Sets how `eval` reads trigonometric functions. Eigenmath itself only knows radians.
pub fn set_angle_mode(angle: AngleMode) {
    ANGLE.store(angle as u8, Ordering::Relaxed);
}

/// Runs Eigenmath code, returning what it printed.
fn run(code: &str) -> Result<String, MathErr> {
    let mut stack = STACK.load(Ordering::Relaxed);
    if stack.is_null() {
        stack =
            librecalc_abi::alloc(STACK_SIZE as u32).map_err(|_| MathErr::OutOfMemory)? as *mut u8;
        STACK.store(stack, Ordering::Relaxed);
    }
    let mut input: Vec<u8> = code.bytes().chain([0]).collect();
    let mut out = vec![0u8; 1024];
    let mut length = 0;
    let status = unsafe {
        eigenmath_eval(
            input.as_mut_ptr(),
            out.as_mut_ptr(),
            out.len(),
            stack,
            STACK_SIZE,
            &mut length,
        )
    };
    let text = String::from_utf8_lossy(&out[..length]).into_owned();
    match status {
        PORT_OK => Ok(text),
        PORT_OUT_OF_MEMORY => Err(MathErr::OutOfMemory),
        PORT_TOO_LONG => Err(MathErr::Overflow),
        _ => Err(error_kind(&text)),
    }
}

/// Eigenmath stops with a message: keep its gist.
fn error_kind(message: &str) -> MathErr {
    let has = |words: &[&str]| words.iter().any(|word| message.contains(word));
    if has(&["memory", "symbol table full"]) {
        MathErr::OutOfMemory
    } else if has(&["depth", "overflow"]) {
        MathErr::Overflow
    } else if has(&["matrix", "dimension", "tensor", "rank", "index"]) {
        MathErr::DimensionMismatch
    } else if has(&["arguments"]) {
        MathErr::InvalidArgCount
    } else if has(&["syntax", "expected", "symbol error"]) {
        MathErr::Syntax
    } else {
        MathErr::DomainError
    }
}

/// Evaluates `input`, written in Calcul's syntax, and writes the exact result in Calcul's
/// notation to `out`.
pub fn eval(input: &str, out: &mut [u8]) -> Result<usize, MathErr> {
    let result = if let Some(factors) = syntax::factor_integer(input) {
        factors
    } else if let Some((polynomial, x)) = syntax::factor_call(input)? {
        factor_polynomial(&polynomial, &x)?
    } else {
        let angle = match ANGLE.load(Ordering::Relaxed) {
            1 => AngleMode::Deg,
            2 => AngleMode::Grad,
            _ => AngleMode::Rad,
        };
        let request = syntax::to_eigenmath(input, angle)?;
        let mut result = Err(MathErr::DomainError); // nothing to show: solve() found no root
        for attempt in core::iter::once(request.expression).chain(request.fallbacks) {
            match run(&attempt) {
                Ok(text) if text.is_empty() => {}
                Ok(text) => {
                    result = Ok(text);
                    break;
                }
                Err(err) => result = Err(err),
            }
        }
        let result = result?;
        if !request.unknowns.is_empty() {
            syntax::from_eigenmath_system(&result, &request.unknowns)?
        } else if request.list {
            syntax::from_eigenmath_list(&result)
        } else {
            from_eigenmath(&result)
        }
    };
    let bytes = result.as_bytes();
    if bytes.len() > out.len() {
        return Err(MathErr::Overflow);
    }
    out[..bytes.len()].copy_from_slice(bytes);
    Ok(bytes.len())
}

/// factor(p, x) for a polynomial `p` (Eigenmath's syntax) with rational coefficients.
fn factor_polynomial(polynomial: &str, x: &str) -> Result<String, MathErr> {
    let coefficients = run(&factor::coefficients_script(polynomial, x))?;
    let mut coefficients = factor::parse_ratios(&coefficients).ok_or(MathErr::DomainError)?; // not rational
    // The last one is the derivative of order MAX_DEGREE + 1: not 0 if the degree is higher,
    // or p isn't a polynomial.
    if coefficients.pop() != Some((0, 1)) {
        return Err(MathErr::DomainError);
    }
    let roots = factor::parse_ratios(&run(&alloc::format!("roots(lcfactor,{x})"))?)
        .ok_or(MathErr::DomainError)?;
    factor::factor(&coefficients, &roots, x).ok_or(MathErr::Overflow)
}

/// Stores `value` (Calcul's syntax, a result of `eval` for example) in the variable `name`,
/// for later evaluations.
pub fn assign(name: &str, value: &str) -> Result<(), MathErr> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(MathErr::Syntax);
    }
    let value = syntax::to_eigenmath(value, AngleMode::Rad)?.expression;
    run(&alloc::format!("{name} = ({value})")).map(drop)
}
