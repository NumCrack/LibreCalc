// SPDX-License-Identifier: GPL-3.0-only
use serde_json::Value;
use std::{collections::BTreeMap, env, fs, path::PathBuf};

// Persisted language IDs follow this order. Append new languages at the end.
const LANGUAGES: [(&str, &str); 3] = [("fr", "Français"), ("en", "English"), ("nl", "Nederlands")];

fn flatten(value: &Value, prefix: &str, entries: &mut BTreeMap<String, Value>) {
    if let Value::Object(object) = value {
        for (key, value) in object {
            let key = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            flatten(value, &key, entries);
        }
    } else {
        entries.insert(prefix.into(), value.clone());
    }
}

fn same_shape(reference: &Value, value: &Value) -> bool {
    match (reference, value) {
        (Value::String(_), Value::String(_)) => true,
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_shape(a, b))
        }
        _ => false,
    }
}

fn rust_value(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        Value::Array(list) => format!(
            "&[{}]",
            list.iter().map(rust_value).collect::<Vec<_>>().join(",")
        ),
        _ => panic!("expected a string, a list, or a list of lists"),
    }
}

fn main() {
    let folder = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let catalogs: Vec<_> = LANGUAGES
        .iter()
        .map(|(code, _)| {
            let path = folder.join(format!("{code}.json"));
            println!("cargo:rerun-if-changed={}", path.display());
            let json = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            let mut entries = BTreeMap::new();
            flatten(&json, "", &mut entries);
            entries
        })
        .collect();
    let english = &catalogs[1];
    let variants: Vec<_> = LANGUAGES
        .iter()
        .map(|(code, _)| format!("{}{}", code[..1].to_uppercase(), &code[1..]))
        .collect();
    let mut out = format!(
        "#[derive(Clone, Copy, PartialEq, Eq, Debug)]\n#[repr(u32)]\npub enum Lang {{ {} }}\nimpl Lang {{\npub const ALL: [Self; {}] = [{}];\npub const fn native_name(self) -> &'static str {{ match self {{",
        variants.join(","),
        variants.len(),
        variants
            .iter()
            .map(|v| format!("Self::{v}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    for (variant, (_, name)) in variants.iter().zip(LANGUAGES) {
        out += &format!("Self::{variant} => {name:?},");
    }
    out += "} } }\n";
    out += "#[cfg(any(not(target_os = \"none\"), feature = \"shared-library\"))]\n";
    out += "static CATALOG: &[(&str, [Text; Lang::ALL.len()])] = &[\n";
    for (key, reference) in english {
        let kind = match reference {
            Value::String(_) => "String",
            Value::Array(list) if list.iter().all(Value::is_string) => "List",
            Value::Array(_) => "Lists",
            _ => panic!("{key}: expected a string or list"),
        };
        out += &format!("({key:?}, [");
        for ((code, _), catalog) in LANGUAGES.iter().zip(&catalogs) {
            let value = catalog.get(key).unwrap_or_else(|| {
                println!("cargo:warning={code}.json: missing {key}, using English");
                reference
            });
            assert!(
                same_shape(reference, value),
                "{code}.json: {key}: translation shape differs from English"
            );
            out += &format!("Text::{kind}({}),", rust_value(value));
        }
        out += "]),\n";
    }
    for ((code, _), catalog) in LANGUAGES.iter().zip(&catalogs) {
        assert!(
            catalog.keys().all(|key| english.contains_key(key)),
            "{code}.json: unknown translation key"
        );
    }
    out += "];\n";
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("catalog.rs"),
        out,
    )
    .unwrap();
}
