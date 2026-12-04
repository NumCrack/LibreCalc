// SPDX-License-Identifier: GPL-3.0-only

#![no_std]
mod status;
pub use status::Error;

pub mod app;
pub use app::{AppAllocator, AppHeader};
pub mod syscalls;
use n0120_hardware::Rect;

pub const SETTINGS: u32 = 0x903F_0000;

pub mod setting;

crate::syscall_definitions!(app_calls);
