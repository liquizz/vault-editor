//! Assignment previews update both room rosters and the dweller's savedRoom.
//! No production task or timer effects are inferred.
use crate::{Dweller, DwellerChanges, Layout, LayoutAction, LayoutDraft, Room, object::Object};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Worker {
    pub room: i64,
    available: bool,
}

fn available(person: &Object) -> bool {
    let Some(health) = person.child("health") else {
        return false;
    };
    let flags = [
        "pregnant",
        "babyReady",
        "WillGoToWasteland",
        "WillBeEvicted",
        "IsEvictedWaitingForFollowers",
        "wasTemporarilyAssigned",
    ];
    health.raw("permaDeath") == Some("false")
        && health.number("healthValue").is_some_and(|v| v > 0.)
        && person.number("deathTime") == Some(-1.)
        && flags.iter().all(|key| person.raw(key) == Some("false"))
}

pub(crate) fn workers(root: &Object) -> Option<BTreeMap<u32, Worker>> {
    let mut workers = BTreeMap::new();
    for raw in root.child("dwellers")?.array("dwellers")? {
        let person: Object = serde_json::from_str(raw.get()).ok()?;
        let id = serde_json::from_str(person.raw("serializeId")?).ok()?;
        let room = serde_json::from_str(person.raw("savedRoom")?).ok()?;
        let worker = Worker {
            room,
            available: available(&person),
        };
        if workers.insert(id, worker).is_some() {
            return None;
        }
    }
    Some(workers)
}

pub(crate) fn conflicts(rooms: &[Room], workers: &BTreeMap<u32, Worker>) -> BTreeSet<u32> {
    let mut unmatched = workers
        .iter()
        .map(|(&id, w)| (id, w.room))
        .collect::<BTreeMap<_, _>>();
    let mut seen = BTreeMap::new();
    let mut bad = BTreeSet::new();
    for room in rooms {
        for &id in room.dwellers.iter().flatten() {
            if unmatched.remove(&id) != Some(i64::from(room.id)) {
                bad.insert(room.id);
            }
            if let Some(other) = seen.insert(id, room.id) {
                bad.insert(other);
            }
            if let Some(other) = workers.get(&id).and_then(|w| u32::try_from(w.room).ok())
                && other != room.id
            {
                bad.insert(other);
            }
        }
    }
    bad.extend(unmatched.values().filter_map(|&id| u32::try_from(id).ok()));
    bad
}

impl Dweller {
    pub fn draft_name(&self, drafts: &DwellerChanges) -> String {
        self.fields
            .iter()
            .filter(|f| f.is_text())
            .map(|f| drafts.get(&(self.id, f.label)).unwrap_or(&f.value).as_str())
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_owned()
    }
    pub fn rating(&self, stat: &'static str, drafts: &DwellerChanges) -> Option<u8> {
        let field = self.field(stat)?;
        let value = drafts.get(&(self.id, stat)).unwrap_or(&field.value);
        let n = field.normalize(value)?.parse::<f64>().ok()?;
        (n.fract() == 0.0 && (1.0..=10.0).contains(&n)).then_some(n as u8)
    }
}

impl Room {
    pub fn job(&self) -> Option<(&'static str, usize)> {
        let stat = match self.kind.as_str() {
            "Geothermal" => "Strength",
            "Cafeteria" => "Agility",
            "WaterPlant" => "Perception",
            "ScienceLab" | "Medbay" => "Intelligence",
            _ => return None,
        };
        Some((stat, usize::from(self.merge_level) * 2))
    }

    fn staffing(&self) -> Result<(&[u32], usize), &'static str> {
        let (_, capacity) = self.job().ok_or("Unsupported assignment room")?;
        if self.conflict {
            return Err("Conflicting assignment records");
        }
        if self.busy || !matches!(self.current_state_name.as_deref(), Some("Working" | "Idle")) {
            return Err("Busy or unknown room state");
        }
        let ids = self.dwellers.as_deref().ok_or("Unknown assignments")?;
        if ids.len() > capacity {
            return Err("Room exceeds capacity");
        }
        Ok((ids, capacity))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Transfer {
    pub id: u32,
    pub source: usize,
    pub target: usize,
    slot: usize,
    destination_slot: usize,
}

impl Layout {
    pub fn receiving(&self, target: usize) -> Result<(), &'static str> {
        let room = self.rooms.get(target).ok_or("Missing destination")?;
        let (ids, limit) = room.staffing()?;
        if ids.len() == limit {
            return Err("Room is full");
        }
        if room.power == Some(false) {
            return Err("Room has no power");
        }
        Ok(())
    }

    pub fn transfer(&self, id: u32, target: usize) -> Result<Transfer, &'static str> {
        self.receiving(target)?;
        let worker = self.workers.get(&id).ok_or("Unknown dweller")?;
        if !worker.available {
            return Err("Dweller unavailable");
        }
        let source = self
            .rooms
            .iter()
            .position(|r| i64::from(r.id) == worker.room)
            .ok_or("Unknown source room")?;
        if target == source {
            return Err("Already assigned here");
        }
        let (ids, _) = self.rooms[source].staffing()?;
        let slot = ids
            .iter()
            .position(|&n| n == id)
            .ok_or("Missing assignment")?;
        Ok(Transfer {
            id,
            source,
            target,
            slot,
            destination_slot: self.rooms[target].dwellers.as_ref().unwrap().len(),
        })
    }

    pub(crate) fn relocate(&mut self, t: Transfer, reverse: bool) {
        let (from, to, remove, insert) = if reverse {
            (t.target, t.source, t.destination_slot, t.slot)
        } else {
            (t.source, t.target, t.slot, t.destination_slot)
        };
        self.rooms[from].dwellers.as_mut().unwrap().remove(remove);
        self.rooms[to]
            .dwellers
            .as_mut()
            .unwrap()
            .insert(insert, t.id);
        self.workers.get_mut(&t.id).unwrap().room = i64::from(self.rooms[to].id);
    }
}
impl LayoutDraft {
    pub fn assign(&mut self, step: Transfer) -> Result<(), &'static str> {
        self.commit_action(LayoutAction::Transfer(step))
    }
}

impl crate::Save {
    pub(crate) fn assignment_edits(
        &self,
        before: &Layout,
        after: &Layout,
        rooms: &BTreeMap<u32, Object>,
        edits: &mut Vec<(std::ops::Range<usize>, String)>,
    ) -> Result<(), crate::Error> {
        use crate::Error::Verification;
        if before.workers == after.workers
            && before
                .rooms
                .iter()
                .zip(&after.rooms)
                .all(|(a, b)| a.dwellers == b.dwellers)
        {
            return Ok(());
        }
        let mut patch = |token: &str, value: String| {
            let start = token.as_ptr() as usize - self.plain.as_ptr() as usize;
            edits.push((start..start + token.len(), value));
        };
        for (old, new) in before.rooms.iter().zip(&after.rooms) {
            if old.dwellers != new.dwellers {
                let token = rooms
                    .get(&old.id)
                    .and_then(|obj| obj.raw("dwellers"))
                    .ok_or(Verification)?;
                patch(
                    token,
                    serde_json::to_string(&new.dwellers).map_err(|_| Verification)?,
                );
            }
        }
        let people = serde_json::from_slice::<Object>(&self.plain)
            .ok()
            .and_then(|root| root.child("dwellers"))
            .and_then(|d| d.array("dwellers"))
            .ok_or(Verification)?;
        for raw in people {
            let person: Object = serde_json::from_str(raw.get()).map_err(|_| Verification)?;
            let id: u32 = serde_json::from_str(person.raw("serializeId").ok_or(Verification)?)
                .map_err(|_| Verification)?;
            let worker = after.workers.get(&id).ok_or(Verification)?;
            if before.workers.get(&id) != Some(worker) {
                patch(
                    person.raw("savedRoom").ok_or(Verification)?,
                    worker.room.to_string(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    fn demo() -> crate::Save {
        crate::Save::open(include_bytes!("../tests/demo.b64")).unwrap()
    }
    fn room(l: &Layout, id: u32) -> usize {
        l.rooms.iter().position(|r| r.id == id).unwrap()
    }
    #[test]
    fn transfer_is_atomic_and_round_trips() {
        let save = demo();
        let mut d = LayoutDraft::new(save.layout().unwrap());
        let power = room(d.layout(), 4);
        let lab = room(d.layout(), 8);
        let t = d.layout().transfer(3, lab).unwrap();
        let stale = d.layout().transfer(2, lab).unwrap();
        d.assign(t).unwrap();
        assert!(d.assign(stale).is_err());
        assert!(d.assign(t).is_err());
        d.undo().unwrap();
        assert_eq!(
            d.layout().rooms[power].dwellers.as_deref(),
            Some([2, 3].as_slice())
        );
        assert_eq!(d.layout().transfer(3, lab), Ok(t));
        d.redo(None).unwrap();
        let copy = save
            .build_copy(
                &Default::default(),
                &Default::default(),
                &Default::default(),
                d.actions(),
            )
            .unwrap();
        let reopened = crate::Save::open(&copy.file).unwrap();
        let mut expected: Value = serde_json::from_slice(&save.plain).unwrap();
        expected["vault"]["rooms"][3]["dwellers"] = json!([2]);
        expected["vault"]["rooms"][7]["dwellers"] = json!([3]);
        expected["dwellers"]["dwellers"][2]["savedRoom"] = 8.into();
        assert_eq!(
            serde_json::from_slice::<Value>(&reopened.plain).unwrap(),
            expected
        );
    }
    #[test]
    fn rejects_unsafe_transfers() {
        let mut l = demo().layout().unwrap();
        let lab = room(&l, 8);
        let power = room(&l, 4);
        assert!(l.transfer(1, lab).is_err());
        assert!(l.transfer(3, power).is_err());
        l.rooms[power].busy = true;
        assert!(l.transfer(3, lab).is_err());
        l.rooms[power].busy = false;
        l.rooms[lab].power = Some(false);
        assert!(l.transfer(3, lab).is_err());
        l.rooms[lab].power = Some(true);
        l.workers.get_mut(&3).unwrap().available = false;
        assert!(l.transfer(3, lab).is_err());
        for id in [2, 4, 5, 6] {
            let t = l.transfer(id, lab).unwrap();
            l.relocate(t, false);
        }
        assert_eq!(l.receiving(lab), Err("Room is full"));
    }
    #[test]
    fn ambiguous_links_flag_both_rooms() {
        let mut l = demo().layout().unwrap();
        let lab = room(&l, 8);
        l.rooms[lab].dwellers = Some(vec![3]);
        assert_eq!(conflicts(&l.rooms, &l.workers), BTreeSet::from([4, 8]));
        l.rooms[lab].dwellers = Some(vec![]);
        l.workers.get_mut(&3).unwrap().room = 8;
        assert_eq!(conflicts(&l.rooms, &l.workers), BTreeSet::from([4, 8]));
    }
}
