// SPDX-License-Identifier: GPL-3.0-only
//! A variable is kept as text, in the calculation app's syntax (`3/4`, `√2`, `[1,2]`), under the
//! shared key `var.<name>`. COPY is SHIFT + x,n,t and PASTE is SHIFT + toolbox, in every app.

use alloc::{string::String, vec, vec::Vec};
use n0120_hardware::keyboard::Key;

const PREFIX: &str = "var.";

pub const VARIABLES: [&str; 27] = [
    "Ans", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q",
    "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
];

fn read(read: impl Fn(&mut [u8]) -> Result<u32, librecalc_abi::Error>) -> Option<String> {
    let mut buffer = vec![0; 256];
    let length = read(&mut buffer).ok()? as usize;
    if length > buffer.len() {
        buffer.resize(length, 0);
        read(&mut buffer).ok()?;
    }
    buffer.truncate(length);
    String::from_utf8(buffer).ok()
}

pub fn variable(name: &str) -> Option<String> {
    let key = alloc::format!("{PREFIX}{name}");
    read(|buffer| librecalc_abi::shared_read(key.as_bytes(), buffer))
}

/// Stores `value` in the variable `name`, for every app. Writing the value it already has
/// does nothing, to spare the flash.
pub fn set_variable(name: &str, value: &str) {
    if variable(name).as_deref() == Some(value) {
        return;
    }
    let key = alloc::format!("{PREFIX}{name}");
    let _ = librecalc_abi::shared_write(key.as_bytes(), value.as_bytes());
}

pub fn delete_variable(name: &str) {
    let key = alloc::format!("{PREFIX}{name}");
    let _ = librecalc_abi::shared_delete(key.as_bytes());
}

pub fn variables() -> Vec<(String, String)> {
    let mut names = Vec::new();
    let mut buffer = [0; 64];
    for index in 0.. {
        let Ok(length) = librecalc_abi::shared_key(index, &mut buffer) else {
            break;
        };
        let key = &buffer[..(length as usize).min(buffer.len())];
        if let Some(name) = core::str::from_utf8(key).ok().and_then(|key| key.strip_prefix(PREFIX)) {
            names.push(String::from(name));
        }
    }
    let rank = |name: &str| VARIABLES.iter().position(|&known| known == name).unwrap_or(usize::MAX);
    names.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.cmp(b)));
    names
        .into_iter()
        .filter_map(|name| Some((variable(&name)?, name)).map(|(value, name)| (name, value)))
        .collect()
}

pub fn copy(text: &str) {
    let mut end = text.len().min(librecalc_abi::CLIPBOARD_SIZE);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let _ = librecalc_abi::clipboard_write(&text.as_bytes()[..end]);
}

pub fn paste() -> Option<String> {
    read(librecalc_abi::clipboard_read).filter(|text| !text.is_empty())
}

impl crate::Ui {
    pub fn take_copy(&mut self) -> bool {
        self.held(Key::ShiftOn) && self.take(Key::XNT)
    }

    pub fn take_paste(&mut self) -> Option<String> {
        (self.held(Key::ShiftOn) && self.take(Key::Toolbox)).then(paste).flatten()
    }
}
