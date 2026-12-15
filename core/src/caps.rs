//! Borrow the exact number token so unknown fields and formatting survive edits.
use serde::Deserialize;
use serde_json::value::RawValue;
use std::ops::Range;

pub const MAX_CAPS: u32 = 999_999;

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
struct Resources<'a> {
    #[serde(borrow, rename = "Nuka")]
    nuka: &'a RawValue,
}

#[derive(Debug)]
pub(crate) struct Caps {
    pub value: u32,
    pub digits: Range<usize>,
}

pub(crate) fn locate(plain: &[u8]) -> Option<Caps> {
    // Derived structs reject duplicate fields along the path.
    let doc: Root = serde_json::from_slice(plain).ok()?;
    let token = doc.vault.storage.resources.nuka.get();
    let digits = match token.split_once('.') {
        Some((integer, fraction)) if fraction.bytes().all(|b| b == b'0') => integer,
        None => token,
        _ => return None,
    };
    let value = digits.parse::<u32>().ok()?;
    let start = digits.as_ptr() as usize - plain.as_ptr() as usize;
    (value <= MAX_CAPS).then_some(Caps {
        value,
        digits: start..start + digits.len(),
    })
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
        assert!(locate(doc.as_bytes()).is_none());
    }
}
