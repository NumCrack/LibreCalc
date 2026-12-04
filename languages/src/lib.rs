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
pub extern "Rust" fn lookup(lang: Lang, key: &str) -> Option<&'static Text> {
    let index = CATALOG.binary_search_by_key(&key, |entry| entry.0).ok()?;
    Some(&CATALOG[index].1[lang as usize])
}

#[cfg(all(target_os = "none", not(feature = "shared-library")))]
pub fn lookup(lang: Lang, key: &str) -> Option<&'static Text> {
    unsafe extern "Rust" {
        fn librecalc_i18n_lookup(lang: Lang, key: &str) -> Option<&'static Text>;
    }
    unsafe { librecalc_i18n_lookup(lang, key) }
}

impl Lang {
    #[cfg(target_os = "none")]
    pub fn current() -> Self {
        librecalc_abi::setting(librecalc_abi::setting::LANGUAGE).map_or(Self::En, Self::from_u32)
    }

    pub fn from_u32(value: u32) -> Self {
        Self::ALL.get(value as usize).copied().unwrap_or(Self::En)
    }

    #[cfg(target_os = "none")]
    pub fn save(self) -> Result<(), librecalc_abi::Error> {
        librecalc_abi::set_setting(librecalc_abi::setting::LANGUAGE, self as u32)
    }

    pub const fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_and_language_ids_are_stable() {
        assert_eq!(Lang::Fr as u32, 0);
        assert_eq!(Lang::En as u32, 1);
        assert_eq!(Lang::Nl as u32, 2);
        assert_eq!(Lang::Fr.t("apps.calculation"), "Calcul");
        assert_eq!(Lang::Nl.t("apps.calculation"), "Rekenen");
        assert_eq!(Lang::from_u32(u32::MAX), Lang::En);
        assert_eq!(Lang::Nl.next(), Lang::Fr);
        assert_eq!(Lang::En.t("Standalone app"), "Standalone app");
    }

    #[test]
    fn list_shapes_survive_catalog_generation() {
        for language in Lang::ALL {
            assert_eq!(language.list("chemistry.element_names").len(), 118);
            let categories = language.list("calculation.toolbox_categories");
            let items = language.lists("calculation.toolbox_items");
            assert_eq!(categories.len(), items.len());
            assert!(items.iter().all(|list| !list.is_empty()));
        }
        assert_eq!(Lang::En.list("chemistry.element_names")[0], "Hydrogen");
    }
}
