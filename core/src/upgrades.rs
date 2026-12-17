//! Preview prices v1. Sources and game-verification limits are in docs/vault-layout.md.
use crate::{Changes, Error, LayoutDraft, Placement, Position, Resource, Room};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Upgrade {
    pub index: usize,
    pub id: u32,
    pub at: Position,
    pub from: u16,
    pub cost: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LayoutAction {
    BuildStorage(Position),
    Place(Placement),
    Transfer(crate::Transfer),
    Upgrade(Upgrade),
}

fn price(room: &Room) -> Result<u32, &'static str> {
    // Columns correspond to one, two and three sections respectively.
    let rates = match room.kind.as_str() {
        "LivingQuarters" | "Geothermal" | "Cafeteria" | "WaterPlant" => {
            [[250, 375, 500], [750, 1125, 1500]]
        }
        "Storage" => [[750, 1125, 1500], [2250, 3375, 4500]],
        "ScienceLab" | "Medbay" => [[1000, 1500, 2000], [3000, 4500, 6000]],
        _ => return Err("Unsupported room"),
    };
    match (room.level, room.merge_level) {
        (3, _) => Err("Maximum level"),
        (1..=2, 1..=3) => Ok(rates[usize::from(room.level - 1)][usize::from(room.merge_level - 1)]),
        _ => Err("Unsupported level or width"),
    }
}

impl LayoutDraft {
    pub fn quote(&self, index: usize) -> Result<Upgrade, &'static str> {
        self.eligible(index)?;
        let room = &self.layout().rooms[index];
        let cost = price(room)?;
        let merges = self.layout().rooms.iter().any(|r| {
            r.row == room.row
                && r.kind == room.kind
                && r.level == room.level + 1
                && (r.col + r.span() == room.col || room.col + room.span() == r.col)
        });
        if merges {
            return Err("Upgrade could merge adjacent rooms");
        }
        Ok(Upgrade {
            index,
            id: room.id,
            at: room.position(),
            from: room.level,
            cost,
        })
    }

    pub fn spent(&self) -> u32 {
        self.actions()
            .iter()
            .map(|action| match action {
                LayoutAction::Upgrade(u) => u.cost,
                LayoutAction::BuildStorage(_)
                | LayoutAction::Place(_)
                | LayoutAction::Transfer(_) => 0,
            })
            .sum()
    }

    pub fn balance(&self, budget: Option<u32>) -> Result<u32, &'static str> {
        budget
            .ok_or("Caps unavailable")?
            .checked_sub(self.spent())
            .ok_or("Insufficient caps")
    }

    pub fn upgrade(&mut self, quote: Upgrade, budget: Option<u32>) -> Result<(), &'static str> {
        self.balance(budget)?
            .checked_sub(quote.cost)
            .ok_or("Insufficient caps")?;
        self.commit_action(LayoutAction::Upgrade(quote))
    }

    pub(crate) fn charge(&self, save: &crate::Save, changes: &mut Changes) -> Result<(), Error> {
        if self.spent() == 0 {
            return Ok(());
        }
        let value = changes
            .get(&Resource::Caps)
            .map(String::as_str)
            .or_else(|| save.value(Resource::Caps))
            .ok_or(Error::InvalidCaps)?;
        let budget = Resource::Caps.normalize(value).and_then(|n| n.parse().ok());
        let remaining = self.balance(budget).map_err(|_| Error::InvalidCaps)?;
        changes.insert(Resource::Caps, remaining.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Save;
    fn demo() -> (Save, LayoutDraft, usize) {
        let save = Save::open(include_bytes!("../tests/demo.b64")).unwrap();
        let data = save.layout().unwrap();
        let storage = data
            .rooms
            .iter()
            .position(|r| r.kind == "Storage" && r.level == 1)
            .unwrap();
        (save, LayoutDraft::new(data), storage)
    }

    #[test]
    fn costs_and_limits() {
        let (_, mut d, i) = demo();
        let q = d.quote(i).unwrap();
        assert_eq!(q.cost, 1125);
        assert!(d.upgrade(q, None).is_err());
        assert!(d.upgrade(q, Some(1124)).is_err());
        assert!(d.upgrade(Upgrade { cost: 1, ..q }, Some(5000)).is_err());
        assert_eq!(d.spent(), 0);
        d.upgrade(q, Some(4500)).unwrap();
        assert!(d.upgrade(q, Some(4500)).is_err());
        let next = d.quote(i).unwrap();
        assert_eq!(next.cost, 3375);
        d.upgrade(next, Some(4500)).unwrap();
        assert_eq!(d.balance(Some(4500)), Ok(0));
        assert_eq!(d.quote(i), Err("Maximum level"));
        assert!(d.remove(0).is_err());
        d.undo().unwrap();
        assert!(d.redo(Some(4499)).is_err());
        assert!(d.can_redo());
        d.redo(Some(4500)).unwrap();
        d.reset();
        assert_eq!(d.spent(), 0);
        assert_eq!(d.quote(i).unwrap(), q);
    }

    #[test]
    fn move_and_upgrade_round_trip() {
        let (save, mut draft, i) = demo();
        let mv = draft.preview(i, (3, 3)).unwrap();
        draft.commit(mv).unwrap();
        draft.upgrade(draft.quote(i).unwrap(), save.caps()).unwrap();
        assert!(draft.remove(0).is_err());
        let build = |caps: &str| {
            save.build_copy(
                &[(Resource::Caps, caps.into())].into_iter().collect(),
                &Default::default(),
                &Default::default(),
                draft.actions(),
            )
        };
        assert!(matches!(build("1000"), Err(Error::InvalidCaps)));
        let copy = build("5000").unwrap();
        let reopened = Save::open(&copy.file).unwrap();
        let mut expected: serde_json::Value = serde_json::from_slice(&save.plain).unwrap();
        expected["vault"]["storage"]["resources"]["Nuka"] = 3875.into();
        let storage = &mut expected["vault"]["rooms"][2];
        storage["row"] = 3.into();
        storage["col"] = 3.into();
        storage["level"] = 2.into();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&reopened.plain).unwrap(),
            expected
        );
    }

    #[test]
    fn prevents_unverified_merges_and_busy_rooms() {
        let (_, draft, i) = demo();
        let mut data = draft.layout().clone();
        assert!(draft.quote(0).is_err());
        assert!(
            draft
                .quote(data.rooms.iter().position(|r| r.kind == "Medbay").unwrap())
                .is_err()
        );
        let adjacent = data
            .rooms
            .iter_mut()
            .find(|r| r.position() == (0, 10))
            .unwrap();
        adjacent.kind = "Storage".into();
        assert_eq!(
            LayoutDraft::new(data).quote(i),
            Err("Upgrade could merge adjacent rooms")
        );
    }
}
