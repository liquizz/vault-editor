use crate::object::Object;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

// Rendering limits for untrusted input, not game rules.
const LIMIT: u16 = 64;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    #[serde(rename = "deserializeID")]
    pub id: u32,
    #[serde(skip)]
    pub planned: bool,
    #[serde(rename = "type")]
    pub kind: String,
    pub row: u16,
    pub col: u16,
    pub merge_level: u16,
    pub level: u16,
    pub current_state_name: Option<String>,
    #[serde(default, deserialize_with = "recorded_power")]
    pub power: Option<bool>,
    pub dwellers: Option<Vec<u32>>,
    #[serde(skip)]
    pub(crate) busy: bool,
    #[serde(skip)]
    pub(crate) conflict: bool,
}

fn recorded_power<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<bool>, D::Error> {
    // An unfamiliar power reading should not hide otherwise usable room geometry.
    let raw = <&serde_json::value::RawValue>::deserialize(input)?;
    Ok(serde_json::from_str(raw.get()).ok())
}

impl Room {
    // Schematic only. Game geometry is unverified.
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
    pub(crate) obstacles_known: bool,
    pub(crate) workers: BTreeMap<u32, crate::staffing::Worker>,
}

impl Layout {
    /// Findings refer to recorded room fields, not projected production or capacity.
    pub fn diagnostics(&self, roster: &crate::Roster) -> Vec<(usize, String)> {
        let mut counts = BTreeMap::new();
        for id in self
            .rooms
            .iter()
            .filter_map(|room| room.dwellers.as_ref())
            .flatten()
        {
            *counts.entry(*id).or_insert(0usize) += 1;
        }
        let mut findings = Vec::new();
        for (index, room) in self.rooms.iter().enumerate() {
            if let Some(message) = room.power_issue() {
                findings.push((index, message.to_owned()));
            }
            if let Some(message) = room.assignment_issue(&counts, roster) {
                findings.push((index, message));
            }
        }
        findings
    }
}

impl Room {
    pub fn power_label(&self) -> &'static str {
        match self.power {
            Some(true) => "On",
            Some(false) => "Off",
            None => "Unknown",
        }
    }

    fn power_issue(&self) -> Option<&'static str> {
        match self.power {
            Some(true) => None,
            Some(false) => Some("Power off"),
            None => Some("Power unknown"),
        }
    }

    fn assignment_issue(
        &self,
        counts: &BTreeMap<u32, usize>,
        roster: &crate::Roster,
    ) -> Option<String> {
        let Some(ids) = &self.dwellers else {
            return Some("Assignments unknown".into());
        };
        let issues = ids
            .iter()
            .filter_map(|id| {
                if counts[id] > 1 {
                    Some(format!("Repeated assignment #{id}"))
                } else if !roster.contains_key(id) {
                    Some(format!("Unresolved dweller #{id}"))
                } else {
                    None
                }
            })
            .collect::<BTreeSet<_>>();
        if issues.is_empty() {
            return self.conflict.then(|| "Unconfirmed room references".into());
        }
        Some(issues.into_iter().collect::<Vec<_>>().join(", "))
    }
}

fn read_room(raw: &serde_json::value::RawValue) -> Option<Room> {
    let mut room: Room = serde_json::from_str(raw.get()).ok()?;
    let fields: Object = serde_json::from_str(raw.get()).ok()?;
    room.busy = fields.number("rushTask") != Some(-1.0)
        || ["mrHandyList", "deadDwellers"]
            .iter()
            .any(|key| fields.array(key).is_none_or(|ids| !ids.is_empty()))
        || fields.raw("broken").is_some_and(|v| v != "false");
    (room.row < LIMIT
        && room.col < LIMIT
        && (1..=3).contains(&room.merge_level)
        && !room.kind.is_empty()
        && room.kind.len() <= 100
        && room.dwellers.as_ref().is_none_or(|ids| ids.len() <= 64))
    .then_some(room)
}

pub(crate) fn locate(plain: &[u8]) -> Option<Layout> {
    let root = serde_json::from_slice::<Object>(plain).ok()?;
    let vault = root.child("vault")?;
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
    let workers = crate::staffing::workers(&root);
    let conflicts = workers
        .as_ref()
        .map(|w| crate::staffing::conflicts(&rooms, w));
    for room in &mut rooms {
        room.conflict = conflicts.as_ref().is_none_or(|bad| bad.contains(&room.id));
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
        .and_then(|raw| serde_json::from_str::<Vec<Rock>>(raw).ok());
    let obstacles_known = rocks.as_ref().is_some_and(|r| r.len() <= 1024)
        && vault
            .raw("ultracite")
            .is_none_or(|_| vault.array("ultracite").is_some_and(|v| v.is_empty()));
    let rocks = rocks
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
        obstacles_known,
        workers: workers.unwrap_or_default(),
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
    fn readings_and_ambiguous_assignments() {
        let malformed = ROOM.replace('{', r#"{"power":0,"#);
        assert_eq!(parse(&malformed).unwrap().rooms[0].power, None);
        let mut layout = parse(ROOM).unwrap();
        let roster = crate::Roster::new();
        assert_eq!(
            layout.diagnostics(&roster),
            vec![
                (0, "Power unknown".into()),
                (0, "Assignments unknown".into())
            ]
        );
        layout.rooms[0].power = Some(true);
        layout.rooms[0].dwellers = Some(vec![]);
        layout.rooms[0].conflict = false;
        assert!(layout.diagnostics(&roster).is_empty());
        layout.rooms[0].power = Some(false);
        layout.rooms[0].dwellers = Some(vec![4, 5]);
        let mut second = layout.rooms[0].clone();
        second.id = 8;
        second.power = Some(true);
        second.dwellers = Some(vec![4]);
        layout.rooms.push(second);
        assert_eq!(
            layout.diagnostics(&roster),
            vec![
                (0, "Power off".into()),
                (0, "Repeated assignment #4, Unresolved dweller #5".into()),
                (1, "Repeated assignment #4".into())
            ]
        );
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
