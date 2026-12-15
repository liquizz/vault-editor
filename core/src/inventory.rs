use crate::{Error, MAX_BYTES, object::Object};
use std::{collections::BTreeMap, ops::Range};

pub const MAX_QUANTITY: usize = 999;
pub type InventoryChanges = BTreeMap<usize, usize>;

const JUNK: &[&str] = &[
    "AlarmClock",
    "BaseballGlove",
    "BrahminHide",
    "Camera",
    "ChemistrySet",
    "DeskFan",
    "DuctTape",
    "GiddyupButtercup",
    "Globe",
    "GoldWatch",
    "MagnifyingGlass",
    "Microscope",
    "MilitaryCircuitBoard",
    "MilitaryDuctTape",
    "Shovel",
    "TeddyBear",
    "ToyCar",
    "TriFoldFlag",
    "Ultracite",
    "Wonderglue",
    "YaoGuaiHide",
    "Yarn",
];
const OUTFITS: &[&str] = &[
    "CourserUniform",
    "EngineerSpecial",
    "FormalWear",
    "InstituteJumper_Advanced",
    "LabCoat_Expert",
    "SynthArmor_Heavy",
    "WastelandSurgeon_Doctor",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub category: String,
    pub id: String,
    pub quantity: usize,
    pub editable: bool,
}
impl Item {
    pub fn label(&self) -> String {
        let mut name = String::new();
        for c in self.id.chars() {
            if c == '_' {
                name.push(' ');
                continue;
            }
            if c.is_uppercase() && !name.is_empty() && !name.ends_with(' ') {
                name.push(' ')
            }
            name.push(c);
        }
        name
    }
    fn new_record(&self) -> String {
        serde_json::json!({"id":self.id,"type":self.category,"hasBeenAssigned":false,"hasRandonWeaponBeenAssigned":false}).to_string()
    }
}

pub(crate) struct Inventory {
    range: Range<usize>,
    records: Vec<(usize, Range<usize>)>,
    pub items: Vec<Item>,
}

fn span(token: &str, plain: &[u8]) -> Range<usize> {
    let start = token.as_ptr() as usize - plain.as_ptr() as usize;
    start..start + token.len()
}

impl Inventory {
    pub fn locate(plain: &[u8]) -> Option<Self> {
        let root: Object = serde_json::from_slice(plain).ok()?;
        let container = root.child("vault")?.child("inventory")?;
        let range = span(container.raw("items")?, plain);
        let mut records = Vec::new();
        let mut items = Vec::new();
        let mut indices = BTreeMap::new();
        let mut index = |category: String, id: String, editable: bool, qty: usize| {
            let key = (category, id, editable);
            let idx = *indices.entry(key.clone()).or_insert_with(|| {
                items.push(Item {
                    category: key.0,
                    id: key.1,
                    quantity: 0,
                    editable,
                });
                items.len() - 1
            });
            items[idx].quantity += qty;
            idx
        };
        for raw in container.array("items")? {
            let obj: Object = serde_json::from_str(raw.get()).ok()?;
            let category: String = serde_json::from_str(obj.raw("type")?).ok()?;
            let id: String = serde_json::from_str(obj.raw("id")?).ok()?;
            let editable = obj.0.len() == 4
                && obj.raw("hasBeenAssigned") == Some("false")
                && obj.raw("hasRandonWeaponBeenAssigned") == Some("false")
                && matches!(category.as_str(), "Junk" | "Outfit" | "Weapon")
                && !id.is_empty();
            let idx = index(category, id, editable, 1);
            records.push((idx, span(raw.get(), plain)));
        }
        for (category, ids) in [("Junk", JUNK), ("Outfit", OUTFITS)] {
            for id in ids {
                index(category.into(), (*id).into(), true, 0);
            }
        }
        Some(Self {
            range,
            records,
            items,
        })
    }

    pub fn edit(
        &self,
        plain: &[u8],
        changes: &InventoryChanges,
    ) -> Result<(Range<usize>, String), Error> {
        for (&idx, &qty) in changes {
            if qty > MAX_QUANTITY || !self.items.get(idx).is_some_and(|item| item.editable) {
                return Err(Error::InvalidInventory);
            }
        }
        let mut result = String::from("[");
        let mut append = |record: &str| -> Result<(), Error> {
            if result.len() + record.len() + 2 > MAX_BYTES {
                return Err(Error::Size);
            }
            if result.len() > 1 {
                result.push(',')
            }
            result.push_str(record);
            Ok(())
        };
        let mut kept = vec![0; self.items.len()];
        // Keep existing records in place, including every opaque or assigned item.
        for (idx, range) in &self.records {
            if changes.get(idx).is_none_or(|&target| kept[*idx] < target) {
                append(std::str::from_utf8(&plain[range.clone()]).map_err(|_| Error::Document)?)?;
                kept[*idx] += 1;
            }
        }
        for (&idx, &qty) in changes {
            let template = self.items[idx].new_record();
            for _ in kept[idx]..qty {
                append(&template)?;
            }
        }
        result.push(']');
        Ok((self.range.clone(), result))
    }
}
