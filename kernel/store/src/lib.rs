// SPDX-License-Identifier: GPL-3.0-only
#![cfg_attr(not(test), no_std)]

pub const BLOCK_SIZE: u32 = 0x1_0000;
pub const MAX_NAME: usize = 64;
pub const MAX_KEY: usize = 64;
pub const MAX_VALUE: usize = 32 * 1024;

const BANK_MAGIC: u32 = u32::from_le_bytes(*b"LCST");
const FORMAT: u32 = 1;
const BANK_HEADER: u32 = 16;
const RECORD_HEADER: u32 = 16;
const DELETED: u16 = 1;
const CHUNK: usize = 256;

pub trait Flash {
    fn size(&self) -> u32;
    fn read(&self, offset: u32, buffer: &mut [u8]);
    fn program(&mut self, offset: u32, data: &[u8]);
    fn erase(&mut self, block: u32);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NotFound,
    NoSpace,
    TooLarge,
    Invalid,
    Io,
}

#[derive(Debug, Clone, Copy)]
pub struct Store {
    bank: u32,
    generation: u32,
    cursor: u32,
    dirty: bool,
}

#[derive(Clone, Copy)]
struct Record {
    offset: u32,
    hash: u32,
    name_len: u32,
    key_len: u32,
    flags: u16,
    data_len: u32,
}

impl Record {
    fn size(&self) -> u32 {
        record_size(self.name_len, self.key_len, self.data_len)
    }

    fn next(&self) -> u32 {
        self.offset + self.size()
    }

    fn body(&self) -> u32 {
        self.offset + RECORD_HEADER
    }

    fn data(&self) -> u32 {
        self.body() + self.name_len + self.key_len
    }

    fn deleted(&self) -> bool {
        self.flags & DELETED != 0
    }
}

fn record_size(name: u32, key: u32, data: u32) -> u32 {
    (RECORD_HEADER + name + key + data).next_multiple_of(4)
}

enum Slot {
    End,
    Torn,
    Record(Record),
}

struct Id<'a> {
    name: &'a [u8],
    key: &'a [u8],
    hash: u32,
}

impl<'a> Id<'a> {
    fn new(name: &'a [u8], key: &'a [u8]) -> Result<Self, Error> {
        if !(1..=MAX_NAME).contains(&name.len()) || !(1..=MAX_KEY).contains(&key.len()) {
            return Err(Error::Invalid);
        }
        let hash = fnv(fnv(fnv(0x811C_9DC5, name), &[0]), key);
        let hash = if hash == u32::MAX { hash - 1 } else { hash };
        Ok(Self { name, key, hash })
    }
}

fn fnv(hash: u32, bytes: &[u8]) -> u32 {
    bytes.iter().fold(hash, |hash, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut index = 0;
    while index < 256 {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[index] = crc;
        index += 1;
    }
    table
};

fn crc(crc: u32, bytes: &[u8]) -> u32 {
    bytes.iter().fold(crc, |crc, &byte| {
        CRC_TABLE[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8)
    })
}

fn word(bytes: &[u8], index: usize) -> u32 {
    u32::from_le_bytes(bytes[index..index + 4].try_into().unwrap())
}

fn chunks(flash: &impl Flash, offset: u32, length: u32, mut each: impl FnMut(u32, &[u8])) {
    let mut buffer = [0; CHUNK];
    let mut done = 0;
    while done < length {
        let part = (length - done).min(CHUNK as u32);
        flash.read(offset + done, &mut buffer[..part as usize]);
        each(done, &buffer[..part as usize]);
        done += part;
    }
}

fn parse(flash: &impl Flash, offset: u32, limit: u32) -> Slot {
    if offset + RECORD_HEADER > limit {
        return Slot::End;
    }
    let mut header = [0; RECORD_HEADER as usize];
    flash.read(offset, &mut header);
    if header.iter().all(|&byte| byte == 0xFF) {
        return Slot::End;
    }
    let record = Record {
        offset,
        hash: word(&header, 0),
        name_len: header[4].into(),
        key_len: header[5].into(),
        flags: u16::from_le_bytes([header[6], header[7]]),
        data_len: word(&header, 8),
    };
    let valid = record.hash != u32::MAX
        && (1..=MAX_NAME).contains(&(record.name_len as usize))
        && (1..=MAX_KEY).contains(&(record.key_len as usize))
        && record.data_len as usize <= MAX_VALUE
        && record.flags & !DELETED == 0
        && offset + record.size() <= limit;
    if valid {
        Slot::Record(record)
    } else {
        Slot::Torn
    }
}

fn record_crc(generation: u32, header: &[u8]) -> u32 {
    crc(crc(!0, &generation.to_le_bytes()), &header[..12])
}

fn check(flash: &impl Flash, generation: u32, record: &Record) -> bool {
    let mut header = [0; RECORD_HEADER as usize];
    flash.read(record.offset, &mut header);
    let mut sum = record_crc(generation, &header);
    let body = record.name_len + record.key_len + record.data_len;
    chunks(flash, record.body(), body, |_, bytes| sum = crc(sum, bytes));
    !sum == word(&header, 12)
}

fn bank_generation(flash: &impl Flash, bank: u32) -> Option<u32> {
    let mut header = [0; BANK_HEADER as usize];
    flash.read(bank, &mut header);
    let generation = word(&header, 8);
    (word(&header, 0) == BANK_MAGIC
        && word(&header, 4) == FORMAT
        && word(&header, 12) == !generation)
        .then_some(generation)
}

fn blank(flash: &impl Flash, block: u32) -> bool {
    let mut blank = true;
    chunks(flash, block, BLOCK_SIZE, |_, bytes| {
        blank &= bytes.iter().all(|&byte| byte == 0xFF)
    });
    blank
}

fn prepare(flash: &mut impl Flash, start: u32, end: u32, limit: u32) -> Result<(), Error> {
    let mut block = start.next_multiple_of(BLOCK_SIZE);
    while block <= end && block < limit {
        if !blank(flash, block) {
            flash.erase(block / BLOCK_SIZE);
            if !blank(flash, block) {
                return Err(Error::Io);
            }
        }
        block += BLOCK_SIZE;
    }
    Ok(())
}

fn identity(flash: &impl Flash, record: &Record) -> ([u8; MAX_NAME + MAX_KEY], usize) {
    let mut bytes = [0; MAX_NAME + MAX_KEY];
    let length = (record.name_len + record.key_len) as usize;
    flash.read(record.body(), &mut bytes[..length]);
    (bytes, length)
}

fn same(flash: &impl Flash, a: &Record, b: &Record) -> bool {
    if a.hash != b.hash || a.name_len != b.name_len || a.key_len != b.key_len {
        return false;
    }
    let ((a, length), (b, _)) = (identity(flash, a), identity(flash, b));
    a[..length] == b[..length]
}

fn matches(flash: &impl Flash, record: &Record, id: &Id) -> bool {
    if record.hash != id.hash
        || record.name_len as usize != id.name.len()
        || record.key_len as usize != id.key.len()
    {
        return false;
    }
    let (bytes, _) = identity(flash, record);
    let (name, rest) = bytes.split_at(id.name.len());
    name == id.name && &rest[..id.key.len()] == id.key
}

fn owned_by(flash: &impl Flash, record: &Record, name: &[u8]) -> bool {
    if record.name_len as usize != name.len() {
        return false;
    }
    let (bytes, _) = identity(flash, record);
    &bytes[..name.len()] == name
}

fn holds(flash: &impl Flash, record: &Record, data: &[u8]) -> bool {
    if record.data_len as usize != data.len() {
        return false;
    }
    let mut same = true;
    chunks(flash, record.data(), record.data_len, |done, bytes| {
        same &= bytes == &data[done as usize..][..bytes.len()]
    });
    same
}

fn walk(flash: &impl Flash, from: u32, limit: u32) -> impl Iterator<Item = Record> {
    let mut offset = from;
    core::iter::from_fn(move || match parse(flash, offset, limit) {
        Slot::Record(record) => {
            offset = record.next();
            Some(record)
        }
        _ => None,
    })
}

impl Store {
    pub fn mount(flash: &mut impl Flash) -> Result<Self, Error> {
        let half = flash.size() / 2;
        let newest = [0, half]
            .into_iter()
            .filter_map(|bank| Some((bank, bank_generation(flash, bank)?)))
            .max_by_key(|&(_, generation)| generation);
        let Some((bank, generation)) = newest else {
            prepare(flash, 0, BANK_HEADER, half)?;
            write_bank_header(flash, 0, 1)?;
            return Ok(Self {
                bank: 0,
                generation: 1,
                cursor: BANK_HEADER,
                dirty: false,
            });
        };
        let mut store = Self {
            bank,
            generation,
            cursor: bank + BANK_HEADER,
            dirty: false,
        };
        loop {
            match parse(flash, store.cursor, bank + half) {
                Slot::End => break,
                Slot::Record(record) if check(flash, generation, &record) => {
                    store.cursor = record.next()
                }
                _ => {
                    store.dirty = true;
                    break;
                }
            }
        }
        Ok(store)
    }

    pub fn read(
        &self,
        flash: &impl Flash,
        name: &[u8],
        key: &[u8],
        buffer: &mut [u8],
    ) -> Result<u32, Error> {
        let id = Id::new(name, key)?;
        let record = self.latest(flash, &id).ok_or(Error::NotFound)?;
        let length = (record.data_len as usize).min(buffer.len());
        flash.read(record.data(), &mut buffer[..length]);
        Ok(record.data_len)
    }

    pub fn write(
        &mut self,
        flash: &mut impl Flash,
        name: &[u8],
        key: &[u8],
        data: &[u8],
    ) -> Result<(), Error> {
        let id = Id::new(name, key)?;
        if data.len() > MAX_VALUE {
            return Err(Error::TooLarge);
        }
        if self
            .latest(flash, &id)
            .is_some_and(|record| holds(flash, &record, data))
        {
            return Ok(());
        }
        self.append(flash, &id, 0, data)
    }

    pub fn delete(&mut self, flash: &mut impl Flash, name: &[u8], key: &[u8]) -> Result<(), Error> {
        let id = Id::new(name, key)?;
        self.latest(flash, &id).ok_or(Error::NotFound)?;
        self.append(flash, &id, DELETED, &[])
    }

    pub fn key(
        &self,
        flash: &impl Flash,
        name: &[u8],
        index: u32,
        buffer: &mut [u8],
    ) -> Result<u32, Error> {
        if !(1..=MAX_NAME).contains(&name.len()) {
            return Err(Error::Invalid);
        }
        let record = self
            .live(flash)
            .filter(|record| owned_by(flash, record, name))
            .nth(index as usize)
            .ok_or(Error::NotFound)?;
        let length = (record.key_len as usize).min(buffer.len());
        flash.read(record.body() + record.name_len, &mut buffer[..length]);
        Ok(record.key_len)
    }

    pub fn usage(&self, flash: &impl Flash) -> (u32, u32) {
        let used = self.live(flash).map(|record| record.size()).sum();
        (used, flash.size() / 2 - BANK_HEADER)
    }

    fn records<'a>(&self, flash: &'a impl Flash) -> impl Iterator<Item = Record> + 'a {
        walk(flash, self.bank + BANK_HEADER, self.cursor)
    }

    fn superseded(&self, flash: &impl Flash, record: &Record) -> bool {
        walk(flash, record.next(), self.cursor).any(|later| same(flash, record, &later))
    }

    fn live<'a>(&self, flash: &'a impl Flash) -> impl Iterator<Item = Record> + 'a {
        let store = *self;
        self.records(flash)
            .filter(move |record| !record.deleted() && !store.superseded(flash, record))
    }

    fn latest(&self, flash: &impl Flash, id: &Id) -> Option<Record> {
        self.records(flash)
            .filter(|record| matches(flash, record, id))
            .last()
            .filter(|record| !record.deleted())
    }

    fn append(
        &mut self,
        flash: &mut impl Flash,
        id: &Id,
        flags: u16,
        data: &[u8],
    ) -> Result<(), Error> {
        let size = record_size(id.name.len() as u32, id.key.len() as u32, data.len() as u32);
        let half = flash.size() / 2;
        if self.dirty || self.cursor + size > self.bank + half {
            self.make_room(flash, id, size)?;
        }

        let start = self.cursor;
        prepare(flash, start, start + size, self.bank + half)?;
        let mut header = [0; RECORD_HEADER as usize];
        header[0..4].copy_from_slice(&id.hash.to_le_bytes());
        header[4] = id.name.len() as u8;
        header[5] = id.key.len() as u8;
        header[6..8].copy_from_slice(&flags.to_le_bytes());
        header[8..12].copy_from_slice(&(data.len() as u32).to_le_bytes());
        let sum = [id.name, id.key, data]
            .iter()
            .fold(record_crc(self.generation, &header), |sum, part| {
                crc(sum, part)
            });
        header[12..16].copy_from_slice(&(!sum).to_le_bytes());

        let mut offset = start;
        for part in [&header[..], id.name, id.key, data] {
            if !part.is_empty() {
                flash.program(offset, part);
            }
            offset += part.len() as u32;
        }
        match parse(flash, start, self.bank + half) {
            Slot::Record(record) if check(flash, self.generation, &record) => {
                self.cursor = record.next();
                Ok(())
            }
            _ => {
                self.dirty = true;
                Err(Error::Io)
            }
        }
    }

    fn make_room(&mut self, flash: &mut impl Flash, id: &Id, size: u32) -> Result<(), Error> {
        let capacity = flash.size() / 2 - BANK_HEADER;
        let (mut own, mut others) = (0, 0);
        for record in self.live(flash) {
            if matches(flash, &record, id) {
                own += record.size();
            } else {
                others += record.size();
            }
        }
        let drop = if own + others + size <= capacity {
            None
        } else if others + size <= capacity {
            Some(id)
        } else {
            return Err(Error::NoSpace);
        };
        self.compact(flash, drop)
    }

    fn compact(&mut self, flash: &mut impl Flash, drop: Option<&Id>) -> Result<(), Error> {
        let half = flash.size() / 2;
        let target = if self.bank == 0 { half } else { 0 };
        let generation = self.generation.wrapping_add(1);
        let limit = target + half;
        let mut cursor = target + BANK_HEADER;
        prepare(flash, target, cursor, limit)?;

        let mut offset = self.bank + BANK_HEADER;
        while let Slot::Record(record) = parse(flash, offset, self.cursor) {
            offset = record.next();
            let gone = record.deleted()
                || self.superseded(flash, &record)
                || drop.is_some_and(|id| matches(flash, &record, id));
            if !gone {
                copy(flash, &record, cursor, generation, limit)?;
                cursor += record.size();
            }
        }

        write_bank_header(flash, target, generation)?;
        *self = Self {
            bank: target,
            generation,
            cursor,
            dirty: false,
        };
        Ok(())
    }
}

fn copy(
    flash: &mut impl Flash,
    record: &Record,
    to: u32,
    generation: u32,
    limit: u32,
) -> Result<(), Error> {
    prepare(flash, to, to + record.size(), limit)?;
    let mut header = [0; RECORD_HEADER as usize];
    flash.read(record.offset, &mut header);
    let body = record.name_len + record.key_len + record.data_len;
    let mut sum = record_crc(generation, &header);
    chunks(flash, record.body(), body, |_, bytes| sum = crc(sum, bytes));
    header[12..16].copy_from_slice(&(!sum).to_le_bytes());
    flash.program(to, &header);

    let mut buffer = [0; CHUNK];
    let mut done = 0;
    while done < body {
        let part = (body - done).min(CHUNK as u32) as usize;
        flash.read(record.body() + done, &mut buffer[..part]);
        flash.program(to + RECORD_HEADER + done, &buffer[..part]);
        done += part as u32;
    }

    let copied = Record {
        offset: to,
        ..*record
    };
    if check(flash, generation, &copied) {
        Ok(())
    } else {
        Err(Error::Io)
    }
}

fn write_bank_header(flash: &mut impl Flash, bank: u32, generation: u32) -> Result<(), Error> {
    let mut header = [0; BANK_HEADER as usize];
    for (index, value) in [BANK_MAGIC, FORMAT, generation, !generation]
        .into_iter()
        .enumerate()
    {
        header[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    flash.program(bank, &header);
    (bank_generation(flash, bank) == Some(generation))
        .then_some(())
        .ok_or(Error::Io)
}

#[cfg(test)]
mod tests;
