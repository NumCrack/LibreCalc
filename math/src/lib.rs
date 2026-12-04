// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

pub mod abi;
pub mod arena;
pub mod bytecode;
pub mod calculus;
pub mod diff;
pub mod linalg;
pub mod parser;
pub mod simplify;
pub mod solvers;
pub mod stats_prob;
pub mod vm;

pub use abi::*;
pub use arena::Arena;

unsafe extern "Rust" {
    static LIBRECALC_MATH_TABLE: MathTable;
}

const TABLE: *const MathTable = &raw const LIBRECALC_MATH_TABLE;

#[inline]
pub fn reset_arena(ctx: &mut MathContext) {
    unsafe { ((*TABLE).reset_arena)(ctx) }
}

#[inline]
pub fn parse(ctx: &mut MathContext, expr: &str) -> Result<ExprId, MathErr> {
    unsafe { ((*TABLE).parse)(ctx, expr) }
}

#[inline]
pub fn simplify(ctx: &mut MathContext, id: ExprId) -> Result<ExprId, MathErr> {
    unsafe { ((*TABLE).simplify)(ctx, id) }
}

#[inline]
pub fn differentiate(ctx: &mut MathContext, id: ExprId, var: &str) -> Result<ExprId, MathErr> {
    unsafe { ((*TABLE).differentiate)(ctx, id, var) }
}

#[inline]
pub fn format_expr(ctx: &MathContext, id: ExprId, out: &mut [u8]) -> usize {
    unsafe { ((*TABLE).format_expr)(ctx, id, out) }
}

#[inline]
pub fn eval_exact(
    ctx: &MathContext,
    id: ExprId,
    settings: &EvalSettings,
) -> Result<Scalar, MathErr> {
    unsafe { ((*TABLE).eval_exact)(ctx, id, settings) }
}

#[inline]
pub fn eval_approx(
    ctx: &MathContext,
    id: ExprId,
    settings: &EvalSettings,
) -> Result<Scalar, MathErr> {
    unsafe { ((*TABLE).eval_approx)(ctx, id, settings) }
}

#[inline]
pub fn format_scalar(val: &Scalar, settings: &EvalSettings, exact: bool, out: &mut [u8]) -> usize {
    unsafe { ((*TABLE).format_scalar)(val, settings, exact, out) }
}

#[inline]
pub fn set_var(ctx: &mut MathContext, name: &str, val: Scalar) -> Result<(), MathErr> {
    unsafe { ((*TABLE).set_var)(ctx, name, val) }
}

#[inline]
pub fn get_var(ctx: &MathContext, name: &str) -> Option<Scalar> {
    unsafe { ((*TABLE).get_var)(ctx, name) }
}

#[inline]
pub fn set_ans(ctx: &mut MathContext, val: Scalar) {
    unsafe { ((*TABLE).set_ans)(ctx, val) }
}

#[inline]
pub fn get_ans(ctx: &MathContext) -> Scalar {
    unsafe { ((*TABLE).get_ans)(ctx) }
}

#[inline]
pub fn compile(ctx: &MathContext, id: ExprId, out: &mut CompiledFn) -> Result<(), MathErr> {
    unsafe { ((*TABLE).compile)(ctx, id, out) }
}

#[inline]
pub fn run_f64(
    ctx: &MathContext,
    func: &CompiledFn,
    x: f64,
    y: f64,
    n: f64,
    angle: AngleMode,
) -> f64 {
    unsafe { ((*TABLE).run_f64)(ctx, func, x, y, n, angle) }
}

#[inline]
pub fn run_seq(ctx: &MathContext, func: &CompiledFn, u_prev: f64, u_prev2: f64, n: i32) -> f64 {
    unsafe { ((*TABLE).run_seq)(ctx, func, u_prev, u_prev2, n) }
}

#[inline]
pub fn num_derivative(
    ctx: &MathContext,
    func: &CompiledFn,
    x: f64,
    order: u8,
    angle: AngleMode,
) -> f64 {
    unsafe { ((*TABLE).num_derivative)(ctx, func, x, order, angle) }
}

#[inline]
pub fn num_integral(ctx: &MathContext, func: &CompiledFn, a: f64, b: f64, angle: AngleMode) -> f64 {
    unsafe { ((*TABLE).num_integral)(ctx, func, a, b, angle) }
}

#[inline]
pub fn find_root(
    ctx: &MathContext,
    func: &CompiledFn,
    a: f64,
    b: f64,
    angle: AngleMode,
) -> Option<f64> {
    unsafe { ((*TABLE).find_root)(ctx, func, a, b, angle) }
}

#[inline]
pub fn find_extremum(
    ctx: &MathContext,
    func: &CompiledFn,
    a: f64,
    b: f64,
    find_max: bool,
    angle: AngleMode,
) -> Option<f64> {
    unsafe { ((*TABLE).find_extremum)(ctx, func, a, b, find_max, angle) }
}

#[inline]
pub fn solve_poly(coeffs: &[f64], roots_out: &mut [Scalar; 3]) -> usize {
    unsafe { ((*TABLE).solve_poly)(coeffs, roots_out) }
}

#[inline]
pub fn solve_linear(
    rows: u8,
    cols: u8,
    aug_matrix: &[f64],
    sol_out: &mut [f64; 8],
) -> Result<u8, MathErr> {
    unsafe { ((*TABLE).solve_linear)(rows, cols, aug_matrix, sol_out) }
}

#[inline]
pub fn mat_mul(
    a_rc: (u8, u8),
    a: &[f64],
    b_rc: (u8, u8),
    b: &[f64],
    out: &mut [f64; 64],
) -> Result<(u8, u8), MathErr> {
    unsafe { ((*TABLE).mat_mul)(a_rc, a, b_rc, b, out) }
}

#[inline]
pub fn mat_det(n: u8, a: &[f64]) -> Result<f64, MathErr> {
    unsafe { ((*TABLE).mat_det)(n, a) }
}

#[inline]
pub fn mat_inv(n: u8, a: &[f64], out: &mut [f64; 64]) -> Result<(), MathErr> {
    unsafe { ((*TABLE).mat_inv)(n, a, out) }
}

#[inline]
pub fn mat_rref(rows: u8, cols: u8, a: &[f64], out: &mut [f64; 64]) -> Result<(), MathErr> {
    unsafe { ((*TABLE).mat_rref)(rows, cols, a, out) }
}

#[inline]
pub fn stats_1d(xs: &[f64], weights: &[f64]) -> Stats1D {
    unsafe { ((*TABLE).stats_1d)(xs, weights) }
}

#[inline]
pub fn regression(xs: &[f64], ys: &[f64], kind: RegKind) -> Result<RegResult, MathErr> {
    unsafe { ((*TABLE).regression)(xs, ys, kind) }
}

#[inline]
pub fn normal_pdf(x: f64, mu: f64, sigma: f64) -> f64 {
    unsafe { ((*TABLE).normal_pdf)(x, mu, sigma) }
}

#[inline]
pub fn normal_cdf(x: f64, mu: f64, sigma: f64) -> f64 {
    unsafe { ((*TABLE).normal_cdf)(x, mu, sigma) }
}

#[inline]
pub fn normal_inv(p: f64, mu: f64, sigma: f64) -> f64 {
    unsafe { ((*TABLE).normal_inv)(p, mu, sigma) }
}

#[inline]
pub fn binomial_pmf(k: u32, n: u32, p: f64) -> f64 {
    unsafe { ((*TABLE).binomial_pmf)(k, n, p) }
}

#[inline]
pub fn binomial_cdf(k: u32, n: u32, p: f64) -> f64 {
    unsafe { ((*TABLE).binomial_cdf)(k, n, p) }
}

#[inline]
pub fn poisson_pmf(k: u32, lambda: f64) -> f64 {
    unsafe { ((*TABLE).poisson_pmf)(k, lambda) }
}

#[inline]
pub fn poisson_cdf(k: u32, lambda: f64) -> f64 {
    unsafe { ((*TABLE).poisson_cdf)(k, lambda) }
}

#[inline]
pub fn student_cdf(t: f64, df: f64) -> f64 {
    unsafe { ((*TABLE).student_cdf)(t, df) }
}

#[inline]
pub fn chi2_cdf(x: f64, df: f64) -> f64 {
    unsafe { ((*TABLE).chi2_cdf)(x, df) }
}

#[inline]
pub fn register_cas_backend(ctx: &mut MathContext, backend: ExternalCasFn) {
    unsafe { ((*TABLE).register_cas_backend)(ctx, backend) }
}

#[inline]
pub fn eval_cas_raw(
    ctx: &mut MathContext,
    input: &str,
    out_buf: &mut [u8],
) -> Result<usize, MathErr> {
    unsafe { ((*TABLE).eval_cas_raw)(ctx, input, out_buf) }
}
