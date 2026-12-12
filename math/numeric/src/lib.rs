// SPDX-License-Identifier: GPL-3.0-only
//! Tests run on the host: `cargo test -p librecalc-numeric --target x86_64-unknown-linux-gnu`.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod expr;
mod format;
pub mod solve;
pub mod special;

pub use expr::{Angle, Error, Expr, Names, parse, value_of};
pub use format::format;
