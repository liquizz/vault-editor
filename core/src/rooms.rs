use crate::object::Object;
use serde::Deserialize;
use std::collections::BTreeSet;

// Rendering limits for untrusted input, not game rules.
const LIMIT: u16 = 64;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    #[serde(rename = "deserializeID")]
    pub id: u32,
    #[serde(rename = "type")]
    pub kind: String,
    pub row: u16,
    pub col: u16,
    pub merge_level: u16,
    pub level: u16,
    pub current_state_name: Option<String>,
    pub dwellers: Option<Vec<u32>>,
}

impl Room {
    // Schematic based on observed column spacing. Never use for placement validation.
    pub fn span(&self) -> u16 {
        if self.kind == "Elevator" {
            1
        } else {
            3 * self.merge_level
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Rock {
    pub r: u16,
    pub c: u16,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub rooms: Vec<Room>,
    pub rocks: Vec<Rock>,
    pub columns: u16,
    pub floors: u16,
    pub overlap: bool,
}

fn read_room(raw: &serde_json::value::RawValue) -> Option<Room> {
    let room: Room = serde_json::from_str(raw.get()).ok()?;
    (room.row < LIMIT
        && room.col < LIMIT
        && (1..=3).contains(&room.merge_level)
        && !room.kind.is_empty()
        && room.kind.len() <= 100
        && room.dwellers.as_ref().is_none_or(|ids| ids.len() <= 64))
    .then_some(room)
}

pub(crate) fn locate(plain: &[u8]) -> Option<Layout> {
    let vault = serde_json::from_slice::<Object>(plain)
        .ok()?
        .child("vault")?;
    let records = vault.array("rooms")?;
    if records.len() > 1024 {
        return None;
    }
    let mut rooms = records
        .into_iter()
        .map(read_room)
        .collect::<Option<Vec<_>>>()?;
    let mut ids = BTreeSet::new();
    if !rooms.iter().all(|room| ids.insert(room.id)) {
        return None;
    }
    rooms.retain(|room| room.kind != "FakeWasteland");
    rooms.sort_by_key(|room| (room.row, room.col));
    let floors = rooms.last()?.row + 1;
    let columns = rooms.iter().map(|room| room.col + room.span()).max()?;
    let overlap = rooms.windows(2).any(|pair| {
        let [a, b] = [&pair[0], &pair[1]];
        a.row == b.row && a.col + a.span() > b.col
    });
    let rocks = vault
        .raw("rocks")
        .and_then(|raw| serde_json::from_str::<Vec<Rock>>(raw).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|rock| rock.r < floors && rock.c < columns)
        .take(1024)
        .collect();
    Some(Layout {
        rooms,
        rocks,
        columns,
        floors,
        overlap,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Save;
    const ROOM: &str =
        r#"{"type":"Cafeteria","deserializeID":4,"row":1,"col":3,"level":1,"mergeLevel":2}"#;
    fn parse(records: &str) -> Option<Layout> {
        locate(format!(r#"{{"vault":{{"rooms":[{records}]}}}}"#).as_bytes())
    }
    #[test]
    fn ambiguous_or_malformed_records_disable_map() {
        assert!(locate(br#"{"vault":{}}"#).is_none());
        assert!(parse("").is_none());
        assert!(parse(&format!("{ROOM},{ROOM}")).is_none());
        for value in ["-1", "null", "99", "1,\"row\":2"] {
            assert!(parse(&ROOM.replace("\"row\":1", &format!("\"row\":{value}"))).is_none());
        }
        let other = ROOM.replace("ID\":4", "ID\":5");
        assert!(parse(&format!("{ROOM},{other}")).unwrap().overlap);
    }
    #[test]
    fn demo_inspection_preserves_save() {
        let bytes = include_bytes!("../tests/demo.b64");
        let save = Save::open(bytes).unwrap();
        let layout = save.layout().unwrap();
        assert_eq!((layout.columns, layout.floors), (26, 4));
        assert!(!layout.overlap);
        assert_eq!(layout.rooms[1].span(), 1);
        assert_eq!(layout.rooms[2].span(), 9);
        assert_eq!(layout.rocks.len(), 2);
        assert_eq!(save.export(None).unwrap().file, bytes);
    }
}
