// SPDX-License-Identifier: GPL-3.0-only

#![no_std]
mod status;
pub use status::Error;

pub mod app;
pub use app::{AppAllocator, AppHeader};
pub mod syscalls;
use n0120_hardware::Rect;

pub mod setting;

pub const USB_PACKET_SIZE: usize = 64;
pub const CLIPBOARD_SIZE: usize = 1024;

crate::syscall_definitions!(app_calls);
