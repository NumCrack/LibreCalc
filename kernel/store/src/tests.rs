// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::collections::BTreeMap;

struct Memory {
    bytes: Vec<u8>,
    budget: Option<usize>,
    cut: bool,
    overwritten: usize,
    erases: usize,
}

impl Memory {
    fn new(blocks: u32) -> Self {
        Self {
            bytes: vec![0xFF; (blocks * BLOCK_SIZE) as usize],
            budget: None,
            cut: false,
            overwritten: 0,
            erases: 0,
        }
    }

    fn spend(&mut self) -> bool {
        match &mut self.budget {
            Some(0) => {
                self.cut = true;
                false
            }
            Some(budget) => {
                *budget -= 1;
                true
            }
            None => true,
        }
    }
}

impl Flash for Memory {
    fn size(&self) -> u32 {
        self.bytes.len() as u32
    }

    fn read(&self, offset: u32, buffer: &mut [u8]) {
        let start = offset as usize;
        buffer.copy_from_slice(&self.bytes[start..start + buffer.len()]);
    }

    fn program(&mut self, offset: u32, data: &[u8]) {
        for (index, &byte) in data.iter().enumerate() {
            if !self.spend() {
                return;
            }
            let target = &mut self.bytes[offset as usize + index];
            if *target & byte != byte {
                self.overwritten += 1;
            }
            *target &= byte;
        }
    }

    fn erase(&mut self, block: u32) {
        let start = (block * BLOCK_SIZE) as usize;
        let already_out = self.cut;
        let length = if self.spend() {
            BLOCK_SIZE
        } else {
            BLOCK_SIZE / 3
        } as usize;
        if !already_out {
            self.bytes[start..start + length].fill(0xFF);
        }
        self.erases += 1;
    }
}

fn value(store: &Store, flash: &Memory, name: &str, key: &str) -> Option<Vec<u8>> {
    let mut buffer = vec![0; MAX_VALUE];
    match store.read(flash, name.as_bytes(), key.as_bytes(), &mut buffer) {
        Ok(length) => Some(buffer[..length as usize].to_vec()),
        Err(Error::NotFound) => None,
        Err(error) => panic!("read failed: {error:?}"),
    }
}

fn keys(store: &Store, flash: &Memory, name: &str) -> Vec<String> {
    let mut buffer = [0; MAX_KEY];
    (0..)
        .map_while(|index| {
            let length = store.key(flash, name.as_bytes(), index, &mut buffer).ok()?;
            Some(String::from_utf8(buffer[..length as usize].to_vec()).unwrap())
        })
        .collect()
}

#[test]
fn writes_read_back_and_survive_a_remount() {
    let mut flash = Memory::new(4);
    let mut store = Store::mount(&mut flash).unwrap();
    store
        .write(&mut flash, b"apps.a", b"history", b"1+1")
        .unwrap();
    store.write(&mut flash, b"apps.a", b"vars", b"A=2").unwrap();
    store
        .write(&mut flash, b"apps.a", b"history", b"1+1\n2*3")
        .unwrap();
    store.write(&mut flash, b"apps.a", b"empty", b"").unwrap();

    let store = Store::mount(&mut flash).unwrap();
    assert_eq!(
        value(&store, &flash, "apps.a", "history").unwrap(),
        b"1+1\n2*3"
    );
    assert_eq!(value(&store, &flash, "apps.a", "vars").unwrap(), b"A=2");
    assert_eq!(value(&store, &flash, "apps.a", "empty").unwrap(), b"");
    assert_eq!(keys(&store, &flash, "apps.a"), ["vars", "history", "empty"]);
    assert_eq!(flash.overwritten, 0);
}

#[test]
fn writing_the_same_value_writes_nothing() {
    let mut flash = Memory::new(4);
    let mut store = Store::mount(&mut flash).unwrap();
    store
        .write(&mut flash, b"apps.a", b"history", b"1+1")
        .unwrap();
    store.write(&mut flash, b"apps.a", b"empty", b"").unwrap();
    let before = flash.bytes.clone();

    store
        .write(&mut flash, b"apps.a", b"history", b"1+1")
        .unwrap();
    store.write(&mut flash, b"apps.a", b"empty", b"").unwrap();
    assert!(flash.bytes == before);

    // A different value, or one of a different length, is still written.
    store
        .write(&mut flash, b"apps.a", b"history", b"1+2")
        .unwrap();
    store
        .write(&mut flash, b"apps.a", b"history", b"1+2\n")
        .unwrap();
    assert_eq!(
        value(&store, &flash, "apps.a", "history").unwrap(),
        b"1+2\n"
    );
    // So is a value written again after its deletion.
    store.write(&mut flash, b"apps.a", b"empty", b"").unwrap();
    store.delete(&mut flash, b"apps.a", b"empty").unwrap();
    store.write(&mut flash, b"apps.a", b"empty", b"").unwrap();
    assert_eq!(value(&store, &flash, "apps.a", "empty").unwrap(), b"");
}

#[test]
fn a_short_buffer_gets_the_start_and_the_whole_length() {
    let mut flash = Memory::new(2);
    let mut store = Store::mount(&mut flash).unwrap();
    store.write(&mut flash, b"app", b"k", b"abcdef").unwrap();
    let mut buffer = [0; 4];
    assert_eq!(store.read(&flash, b"app", b"k", &mut buffer), Ok(6));
    assert_eq!(&buffer, b"abcd");
}

#[test]
fn apps_do_not_see_each_others_keys() {
    let mut flash = Memory::new(2);
    let mut store = Store::mount(&mut flash).unwrap();
    store
        .write(&mut flash, b"apps.a", b"key", b"from a")
        .unwrap();
    store
        .write(&mut flash, b"apps.ab", b"key", b"from ab")
        .unwrap();
    assert_eq!(value(&store, &flash, "apps.a", "key").unwrap(), b"from a");
    assert_eq!(value(&store, &flash, "apps.ab", "key").unwrap(), b"from ab");
    assert_eq!(keys(&store, &flash, "apps.a"), ["key"]);
    assert_eq!(value(&store, &flash, "apps.b", "key"), None);
}

#[test]
fn deleting_removes_the_key() {
    let mut flash = Memory::new(2);
    let mut store = Store::mount(&mut flash).unwrap();
    store.write(&mut flash, b"app", b"k", b"v").unwrap();
    store.delete(&mut flash, b"app", b"k").unwrap();
    assert_eq!(store.delete(&mut flash, b"app", b"k"), Err(Error::NotFound));
    let store = Store::mount(&mut flash).unwrap();
    assert_eq!(value(&store, &flash, "app", "k"), None);
    assert!(keys(&store, &flash, "app").is_empty());
}

#[test]
fn rejects_bad_names_keys_and_values() {
    let mut flash = Memory::new(2);
    let mut store = Store::mount(&mut flash).unwrap();
    let long = [b'k'; MAX_KEY + 1];
    assert_eq!(
        store.write(&mut flash, b"app", b"", b""),
        Err(Error::Invalid)
    );
    assert_eq!(store.write(&mut flash, b"", b"k", b""), Err(Error::Invalid));
    assert_eq!(
        store.write(&mut flash, b"app", &long, b""),
        Err(Error::Invalid)
    );
    let big = vec![0; MAX_VALUE + 1];
    assert_eq!(
        store.write(&mut flash, b"app", b"k", &big),
        Err(Error::TooLarge)
    );
}

#[test]
fn compaction_keeps_the_newest_values() {
    let mut flash = Memory::new(2);
    let mut store = Store::mount(&mut flash).unwrap();
    store
        .write(&mut flash, b"app", b"kept", b"untouched")
        .unwrap();
    for round in 0..200u32 {
        let data = vec![round as u8; 3000];
        store.write(&mut flash, b"app", b"big", &data).unwrap();
    }
    assert!(
        store.generation > 5,
        "the log should have wrapped many times"
    );
    let store = Store::mount(&mut flash).unwrap();
    assert_eq!(
        value(&store, &flash, "app", "big").unwrap(),
        vec![199; 3000]
    );
    assert_eq!(value(&store, &flash, "app", "kept").unwrap(), b"untouched");
    assert_eq!(flash.overwritten, 0);
}

#[test]
fn a_full_store_refuses_without_losing_data() {
    let mut flash = Memory::new(2);
    let mut store = Store::mount(&mut flash).unwrap();
    let data = vec![7; 20_000];
    store.write(&mut flash, b"app", b"one", &data).unwrap();
    store.write(&mut flash, b"app", b"two", &data).unwrap();
    store.write(&mut flash, b"app", b"three", &data).unwrap();
    assert_eq!(
        store.write(&mut flash, b"app", b"four", &data),
        Err(Error::NoSpace)
    );
    // Replacing a value may use the room the old one frees.
    store
        .write(&mut flash, b"app", b"three", &vec![8; 20_000])
        .unwrap();
    let store = Store::mount(&mut flash).unwrap();
    assert_eq!(value(&store, &flash, "app", "one").unwrap(), data);
    assert_eq!(
        value(&store, &flash, "app", "three").unwrap(),
        vec![8; 20_000]
    );
    assert_eq!(value(&store, &flash, "app", "four"), None);
}

#[test]
fn erases_happen_only_when_the_log_reaches_a_block() {
    let mut flash = Memory::new(4);
    let mut store = Store::mount(&mut flash).unwrap();
    for _ in 0..50 {
        store.write(&mut flash, b"app", b"k", b"small").unwrap();
    }
    assert_eq!(flash.erases, 0, "a fresh region needs no erase");
}

struct Random(u64);

impl Random {
    fn next(&mut self, below: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % u64::from(below)) as u32
    }
}

enum Op {
    Write(&'static str, String, Vec<u8>),
    Delete(&'static str, String),
}

fn script(seed: u64, count: usize) -> Vec<Op> {
    let mut random = Random(seed);
    (0..count)
        .map(|step| {
            let name = ["apps.a", "apps.b"][random.next(2) as usize];
            let key = format!("k{}", random.next(5));
            if random.next(8) == 0 {
                Op::Delete(name, key)
            } else {
                let length = random.next(6000) as usize;
                Op::Write(name, key, vec![step as u8; length])
            }
        })
        .collect()
}

type Model = BTreeMap<(&'static str, String), Vec<u8>>;

fn run(flash: &mut Memory, ops: &[Op]) -> (Model, Model) {
    let mut model = Model::new();
    let mut store = match Store::mount(flash) {
        Ok(store) => store,
        // Cut while formatting the empty region.
        Err(_) if flash.cut => return (model.clone(), model),
        Err(error) => panic!("mount failed: {error:?}"),
    };
    for op in ops {
        let before = model.clone();
        let result = match op {
            Op::Write(name, key, data) => {
                let result = store.write(flash, name.as_bytes(), key.as_bytes(), data);
                if result.is_ok() {
                    model.insert((name, key.clone()), data.clone());
                }
                result
            }
            Op::Delete(name, key) => {
                let result = store.delete(flash, name.as_bytes(), key.as_bytes());
                if result.is_ok() {
                    model.remove(&(name, key.clone()));
                }
                result
            }
        };
        if flash.cut {
            // The op may or may not have taken effect.
            let mut after = before.clone();
            match op {
                Op::Write(name, key, data) => _ = after.insert((name, key.clone()), data.clone()),
                Op::Delete(name, key) => _ = after.remove(&(name, key.clone())),
            }
            return (before, after);
        }
        match result {
            Ok(()) | Err(Error::NoSpace) | Err(Error::NotFound) => {}
            Err(error) => panic!("{error:?} without a power cut"),
        }
    }
    (model.clone(), model)
}

fn contents(flash: &mut Memory) -> Model {
    let store = Store::mount(flash).unwrap();
    let mut found = Model::new();
    for name in ["apps.a", "apps.b"] {
        for key in keys(&store, flash, name) {
            let data = value(&store, flash, name, &key).unwrap();
            found.insert((name, key), data);
        }
    }
    found
}

#[test]
fn a_power_cut_loses_at_most_the_write_it_interrupted() {
    let ops = script(0x5EED, 120);
    let mut total = Memory::new(2);
    total.budget = Some(usize::MAX);
    run(&mut total, &ops);
    let spent = usize::MAX - total.budget.unwrap();
    assert!(total.overwritten == 0);

    let mut random = Random(42);
    for attempt in 0..400 {
        let cut = if attempt < 40 {
            attempt
        } else {
            random.next(spent as u32) as usize
        };
        let mut flash = Memory::new(2);
        flash.budget = Some(cut);
        let (before, after) = run(&mut flash, &ops);
        flash.budget = None;
        flash.cut = false;

        let found = contents(&mut flash);
        assert!(
            found == before || found == after,
            "cut after {cut} operations: the store holds neither the old nor the new values"
        );

        // The store keeps working after the cut.
        let mut store = Store::mount(&mut flash).unwrap();
        store
            .write(&mut flash, b"apps.a", b"after", b"cut")
            .unwrap();
        let store = Store::mount(&mut flash).unwrap();
        assert_eq!(value(&store, &flash, "apps.a", "after").unwrap(), b"cut");
        for ((name, key), data) in &found {
            assert_eq!(&value(&store, &flash, name, key).unwrap(), data);
        }
    }
}
