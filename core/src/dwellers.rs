//! Track borrowed JSON token offsets so editing a name never rewrites the roster.
use serde::Deserialize;
use serde_json::{Value, value::RawValue};
use std::{collections::BTreeMap, ops::Range};

pub const SPECIAL: [&str; 7] = [
    "Strength",
    "Perception",
    "Endurance",
    "Charisma",
    "Intelligence",
    "Agility",
    "Luck",
];
pub type DwellerChanges = BTreeMap<(u32, &'static str), String>;
pub type Roster = BTreeMap<u32, Dweller>;

#[derive(Clone)]
pub struct Dweller {
    pub id: u32,
    pub fields: Vec<Attribute>,
}
impl Dweller {
    pub fn field(&self, label: &str) -> Option<&Attribute> {
        self.fields.iter().find(|f| f.label == label)
    }
    pub fn name(&self) -> String {
        self.fields
            .iter()
            .filter(|f| f.is_text())
            .map(|f| f.value.as_str())
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_owned()
    }
}

#[derive(Clone)]
pub struct Attribute {
    pub label: &'static str,
    pub value: String,
    pub hint: String,
    range: Range<usize>,
    bounds: Option<(f64, f64)>,
}
impl Attribute {
    pub fn is_text(&self) -> bool {
        self.bounds.is_none()
    }
    pub fn normalize(&self, input: &str) -> Option<String> {
        if self.value == input {
            return Some(input.into());
        }
        let Some((min, max)) = self.bounds else {
            return (input.trim() == input
                && (self.label == "Last name" || !input.is_empty())
                && input.chars().count() <= 32
                && !input.chars().any(char::is_control))
            .then(|| input.to_owned());
        };
        let decimal = matches!(self.label, "Health" | "Happiness");
        if let Some((_, frac)) = input.split_once('.')
            && (!decimal || frac.is_empty() || frac.len() > 2)
        {
            return None;
        }
        if input.starts_with('.') || !input.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return None;
        }
        let n = input.parse::<f64>().ok()?;
        (min..=max).contains(&n).then(|| n.to_string())
    }
    pub(crate) fn edit(&self, input: &str) -> Option<(Range<usize>, String)> {
        let text = self.normalize(input)?;
        let token = if self.is_text() {
            serde_json::to_string(&text).ok()?
        } else {
            text
        };
        Some((self.range.clone(), token))
    }
}

// Read objects through MapAccess to reject duplicate keys, including escaped ones.
struct Object<'a>(BTreeMap<String, &'a RawValue>);
impl<'de> Deserialize<'de> for Object<'de> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Object<'de>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut fields = BTreeMap::new();
                while let Some((key, value)) = map.next_entry()? {
                    if fields.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("duplicate key"));
                    }
                }
                Ok(Object(fields))
            }
        }
        d.deserialize_map(Visitor)
    }
}
impl<'a> Object<'a> {
    fn raw(&self, key: &str) -> Option<&'a str> {
        Some(self.0.get(key)?.get())
    }
    fn child(&self, key: &str) -> Option<Self> {
        serde_json::from_str(self.raw(key)?).ok()
    }
    fn array(&self, key: &str) -> Option<Vec<&'a RawValue>> {
        serde_json::from_str(self.raw(key)?).ok()
    }
    fn number(&self, key: &str) -> Option<f64> {
        serde_json::from_str(self.raw(key)?).ok()
    }
}

fn parse(person: Object<'_>, base: usize) -> Option<Dweller> {
    let id = serde_json::from_str(person.raw("serializeId")?).ok()?;
    let mut fields = Vec::new();
    let mut add = |label, token: Option<&str>, bounds: Option<(f64, f64)>| {
        let token = token?;
        let (value, hint) = match (serde_json::from_str::<Value>(token).ok()?, bounds) {
            (Value::String(s), None) => (s, "Up to 32 characters".to_owned()),
            (Value::Number(n), Some((min, max))) => {
                let n = n.as_f64()?;
                if !(min..=max).contains(&n)
                    || (!matches!(label, "Health" | "Happiness") && n.fract() != 0.)
                {
                    return None;
                }
                (n.to_string(), format!("{min}–{max}"))
            }
            _ => return None,
        };
        let start = token.as_ptr() as usize - base;
        fields.push(Attribute {
            label,
            value,
            hint,
            bounds,
            range: start..start + token.len(),
        });
        Some(())
    };
    add("First name", person.raw("name"), None)?;
    add("Last name", person.raw("lastName"), None);
    if let Some(exp) = person.child("experience") {
        add("Level", exp.raw("currentLevel"), Some((1., 50.)));
    }
    if let Some(h) = person.child("happiness") {
        add("Happiness", h.raw("happinessValue"), Some((0., 100.)));
    }
    if let Some(h) = person.child("health")
        && h.raw("permaDeath") == Some("false")
        && h.number("radiationValue") == Some(0.)
        && let Some(max) = h.number("maxHealth")
    {
        add("Health", h.raw("healthValue"), Some((1., max)));
    }
    if let Some(stats) = person.child("stats").and_then(|s| s.array("stats"))
        && stats.len() == 8
    {
        for (label, stat) in SPECIAL.into_iter().zip(&stats[1..]) {
            if let Ok(entry) = serde_json::from_str::<Object>(stat.get()) {
                add(label, entry.raw("value"), Some((1., 10.)));
            }
        }
    }
    Some(Dweller { id, fields })
}

pub(crate) fn locate(plain: &[u8]) -> Option<Roster> {
    let root: Object = serde_json::from_slice(plain).ok()?;
    let mut roster = Roster::new();
    for raw in root.child("dwellers")?.array("dwellers")? {
        let person = parse(
            serde_json::from_str(raw.get()).ok()?,
            plain.as_ptr() as usize,
        )?;
        if roster.insert(person.id, person).is_some() {
            return None;
        }
    }
    Some(roster)
}

#[test]
fn rejects_duplicate_ids_and_duplicate_keys() {
    for entries in [
        r#"{"serializeId":1,"name":"A"},{"serializeId":1,"name":"B"}"#,
        r#"{"serializeId":1,"name":"A","\u006eame":"B"}"#,
    ] {
        let doc = r#"{"dwellers":{"dwellers":[ENTRIES]}}"#.replace("ENTRIES", entries);
        assert!(locate(doc.as_bytes()).is_none());
    }
}
