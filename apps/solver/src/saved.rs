// SPDX-License-Identifier: GPL-3.0-only
//! The last inputs of each mode: a format byte, a choice (the degree, the size), then texts with
//! their length before them.

use alloc::{string::String, vec, vec::Vec};

const FORMAT: u8 = 1;

pub fn load(key: &[u8]) -> Option<(u8, Vec<String>)> {
    let mut buffer = vec![0; 512];
    let length = librecalc_abi::store_read(key, &mut buffer).ok()? as usize;
    if length > buffer.len() {
        buffer.resize(length, 0);
        librecalc_abi::store_read(key, &mut buffer).ok()?;
    }
    buffer.truncate(length);
    let (&[format, choice], mut rest) = buffer.split_first_chunk::<2>()?;
    if format != FORMAT {
        return None;
    }
    let mut texts = Vec::new();
    while let Some((&length, tail)) = rest.split_first_chunk::<2>() {
        let length = u16::from_le_bytes(length) as usize;
        texts.push(String::from_utf8(tail.get(..length)?.into()).ok()?);
        rest = &tail[length..];
    }
    Some((choice, texts))
}

pub fn save(key: &[u8], choice: u8, texts: &[&str]) {
    let mut out = vec![FORMAT, choice];
    for text in texts {
        let text = &text.as_bytes()[..text.len().min(u16::MAX as usize)];
        out.extend_from_slice(&(text.len() as u16).to_le_bytes());
        out.extend_from_slice(text);
    }
    let _ = librecalc_abi::store_write(key, &out);
}
