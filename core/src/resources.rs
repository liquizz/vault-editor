//! Borrow the exact number token so unknown fields and formatting survive edits.
use serde::Deserialize;
use serde_json::value::RawValue;
use std::ops::Range;

#[derive(Deserialize)]
struct Root<'a> {
    #[serde(borrow)]
    vault: Vault<'a>,
}
#[derive(Deserialize)]
struct Vault<'a> {
    #[serde(borrow)]
    storage: Storage<'a>,
}
#[derive(Deserialize)]
struct Storage<'a> {
    #[serde(borrow)]
    resources: Resources<'a>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Resources<'a> {
    #[serde(borrow)]
    nuka: Option<&'a RawValue>,
    #[serde(borrow)]
    food: Option<&'a RawValue>,
    #[serde(borrow)]
    water: Option<&'a RawValue>,
    #[serde(borrow)]
    energy: Option<&'a RawValue>,
    #[serde(borrow)]
    stim_pack: Option<&'a RawValue>,
    #[serde(borrow)]
    rad_away: Option<&'a RawValue>,
    #[serde(borrow)]
    nuka_cola_quantum: Option<&'a RawValue>,
}

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Resource {
    Caps,
    Quantum,
    Food,
    Water,
    Power,
    Stimpaks,
    RadAway,
}

impl Resource {
    pub fn fractional(self) -> bool {
        matches!(self, Self::Food | Self::Water | Self::Power)
    }

    // Normalize as decimal text to avoid floating-point rounding in previews.
    pub fn normalize(self, input: &str) -> Option<String> {
        let (whole, decimal) = match input.split_once('.') {
            Some((_, "")) => return None,
            Some((whole, fraction)) => (whole, fraction),
            None => (input, ""),
        };
        if whole.is_empty()
            || !whole
                .bytes()
                .chain(decimal.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let n = whole.parse::<u32>().ok()?;
        let fraction = decimal.trim_end_matches('0');
        if n > 999_999
            || (!fraction.is_empty() && (!self.fractional() || n == 999_999 || fraction.len() > 2))
        {
            return None;
        }
        Some(if fraction.is_empty() {
            n.to_string()
        } else {
            format!("{n}.{fraction}")
        })
    }
}

pub type Changes = BTreeMap<Resource, String>;
pub(crate) struct Field {
    pub value: String,
    pub range: Range<usize>,
    pub precision: usize,
}
pub(crate) type Fields = BTreeMap<Resource, Field>;

pub(crate) fn locate(plain: &[u8]) -> Fields {
    // Serde rejects duplicate known keys anywhere along the storage path.
    let Ok(doc) = serde_json::from_slice::<Root>(plain) else {
        return Fields::new();
    };
    let r = doc.vault.storage.resources;
    use Resource::*;
    [
        (Caps, r.nuka),
        (Quantum, r.nuka_cola_quantum),
        (Food, r.food),
        (Water, r.water),
        (Power, r.energy),
        (Stimpaks, r.stim_pack),
        (RadAway, r.rad_away),
    ]
    .into_iter()
    .filter_map(|(kind, raw)| {
        let token = raw?.get();
        let value = kind.normalize(token)?;
        let start = token.as_ptr() as usize - plain.as_ptr() as usize;
        let precision = token.split_once('.').map_or(0, |(_, frac)| frac.len());
        Some((
            kind,
            Field {
                value,
                range: start..start + token.len(),
                precision,
            },
        ))
    })
    .collect()
}

#[test]
fn rejects_ambiguous_values() {
    for value in [
        "-1",
        "1.5",
        "null",
        "1e5",
        "1000000",
        r#""4""#,
        r#"1,"Nuka":2"#,
    ] {
        let doc = r#"{"vault":{"storage":{"resources":{"Nuka":VALUE}}}}"#.replace("VALUE", value);
        assert!(locate(doc.as_bytes()).is_empty());
    }
}
