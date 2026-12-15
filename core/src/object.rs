use serde::Deserialize;
use serde_json::value::RawValue;
use std::collections::BTreeMap;
// Read objects through MapAccess to reject duplicate keys, including escaped ones.
pub(crate) struct Object<'a>(pub(crate) BTreeMap<String, &'a RawValue>);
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
    pub fn raw(&self, key: &str) -> Option<&'a str> {
        Some(self.0.get(key)?.get())
    }
    pub fn child(&self, key: &str) -> Option<Self> {
        serde_json::from_str(self.raw(key)?).ok()
    }
    pub fn array(&self, key: &str) -> Option<Vec<&'a RawValue>> {
        serde_json::from_str(self.raw(key)?).ok()
    }
    pub fn number(&self, key: &str) -> Option<f64> {
        serde_json::from_str(self.raw(key)?).ok()
    }
}
