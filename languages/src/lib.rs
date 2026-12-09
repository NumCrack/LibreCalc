// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

pub enum Text {
    String(&'static str),
    List(&'static [&'static str]),
    Lists(&'static [&'static [&'static str]]),
}

include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

#[cfg(any(not(target_os = "none"), feature = "shared-library"))]
#[cfg_attr(target_os = "none", unsafe(export_name = "librecalc_i18n_lookup"))]
extern "Rust" fn lookup(lang: Lang, key: &str) -> Option<&'static Text> {
    let index = CATALOG.binary_search_by_key(&key, |entry| entry.0).ok()?;
    Some(&CATALOG[index].1[lang as usize])
}

#[cfg(all(target_os = "none", not(feature = "shared-library")))]
fn lookup(lang: Lang, key: &str) -> Option<&'static Text> {
    unsafe extern "Rust" {
        fn librecalc_i18n_lookup(lang: Lang, key: &str) -> Option<&'static Text>;
    }
    unsafe { librecalc_i18n_lookup(lang, key) }
}

impl Lang {
    #[cfg(target_os = "none")]
    pub fn current() -> Self {
        let value = librecalc_abi::setting(librecalc_abi::setting::LANGUAGE).unwrap_or(Self::En as u32);
        Self::ALL.get(value as usize).copied().unwrap_or(Self::En)
    }

    pub fn t(self, key: &str) -> &str {
        match lookup(self, key) {
            Some(Text::String(text)) => text,
            _ => key,
        }
    }

    pub fn list(self, key: &str) -> &'static [&'static str] {
        match lookup(self, key) {
            Some(Text::List(list)) => list,
            _ => panic!("expected a translation list: {key}"),
        }
    }

    pub fn lists(self, key: &str) -> &'static [&'static [&'static str]] {
        match lookup(self, key) {
            Some(Text::Lists(list)) => list,
            _ => panic!("expected translation lists: {key}"),
        }
    }
}
