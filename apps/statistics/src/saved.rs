// SPDX-License-Identifier: GPL-3.0-only
//! The series and their models, kept between runs: a format byte, then for each series its
//! model and its rows (a u16 count, then x and the second column as f64, NaN when empty).

use crate::analysis::Model;
use alloc::{vec, vec::Vec};

const KEY: &[u8] = b"series";
const FORMAT: u8 = 1;

pub type Series = Vec<[f64; 2]>;

pub fn save(series: &[Series; 3], models: &[Model; 3]) {
    let mut out = vec![FORMAT];
    for (rows, model) in series.iter().zip(models) {
        out.push(Model::ALL.iter().position(|m| m == model).unwrap_or(0) as u8);
        out.extend_from_slice(&(rows.len() as u16).to_le_bytes());
        for value in rows.iter().flatten() {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    let _ = librecalc_abi::store_write(KEY, &out);
}

pub fn load() -> Option<([Series; 3], [Model; 3])> {
    let mut data = vec![0; 8192];
    let length = librecalc_abi::store_read(KEY, &mut data).ok()? as usize;
    data.truncate(length);
    let mut rest = data.strip_prefix(&[FORMAT])?;
    let mut take = |count: usize| {
        let (head, tail) = rest.split_at_checked(count)?;
        rest = tail;
        Some(head)
    };
    let (mut series, mut models) = (<[Series; 3]>::default(), [Model::Linear; 3]);
    for (rows, model) in series.iter_mut().zip(&mut models) {
        *model = *Model::ALL.get(take(1)?[0] as usize)?;
        let count = u16::from_le_bytes(take(2)?.try_into().ok()?);
        for _ in 0..count {
            let mut value = || Some(f64::from_le_bytes(take(8)?.try_into().ok()?));
            rows.push([value()?, value()?]);
        }
    }
    Some((series, models))
}
