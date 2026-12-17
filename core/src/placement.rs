//! Reversible schematic previews. These rules do not authorize game exports.
use crate::{Layout, LayoutAction, Room};
use std::collections::{BTreeSet, VecDeque};

pub type Position = (u16, u16);
type Check<T> = Result<T, &'static str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Placement {
    pub source: usize,
    pub from: Position,
    pub to: Position,
    pub swap: Option<usize>,
}

impl Room {
    pub fn position(&self) -> Position {
        (self.row, self.col)
    }

    pub fn movable(&self) -> Check<()> {
        if self.planned {
            return Err("Planned Storage · Undo construction to relocate");
        }
        if !matches!(
            self.kind.as_str(),
            "Storage"
                | "LivingQuarters"
                | "ScienceLab"
                | "Medbay"
                | "Geothermal"
                | "Cafeteria"
                | "WaterPlant"
        ) {
            return Err("Fixed or unsupported room");
        }
        if self.dwellers.as_deref() != Some(&[]) {
            return Err("Occupied or missing assignments");
        }
        if self.conflict || self.busy || self.current_state_name.as_deref() != Some("Idle") {
            return Err("Room is busy or idle status is unconfirmed");
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct LayoutDraft {
    layout: Layout,
    sandbox: bool,
    done: Vec<LayoutAction>,
    groups: Vec<(usize, Option<String>)>,
    undone: Vec<(Vec<LayoutAction>, Option<String>)>,
}

impl LayoutDraft {
    pub fn new(layout: Layout) -> Self {
        Self {
            layout,
            sandbox: false,
            done: vec![],
            groups: vec![],
            undone: vec![],
        }
    }
    pub fn layout(&self) -> &Layout {
        &self.layout
    }
    pub fn actions(&self) -> &[LayoutAction] {
        &self.done
    }
    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn eligible(&self, index: usize) -> Check<()> {
        if self.layout.overlap || !self.layout.obstacles_known {
            return Err("Unresolved footprints or obstacles");
        }
        self.layout
            .rooms
            .get(index)
            .ok_or("Unknown room")?
            .movable()
    }

    fn swap_partner(&self, source: usize, i: usize) -> Check<Option<usize>> {
        if i == source {
            return Err("Choose a different location");
        }
        let other = &self.layout.rooms[i];
        other.movable()?;
        if self.layout.rooms[source].span() != other.span() {
            return Err("Swaps require equal widths");
        }
        Ok(Some(i))
    }

    fn destination(&self, source: Option<usize>, span: u16, to: Position) -> Check<Option<usize>> {
        let (row, col) = to;
        let end = col.checked_add(span).ok_or("Outside vault")?;
        if row >= self.layout.floors || end > self.layout.columns || (row == 0 && col < 3) {
            return Err("Outside vault");
        }
        if self
            .layout
            .rocks
            .iter()
            .any(|r| r.r == row && (col..end).contains(&r.c))
        {
            return Err("Rock blocks this footprint");
        }
        let mut aligned = false;
        for (i, other) in self
            .layout
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| r.row == row)
        {
            if let Some(source) = source
                && other.position() == to
            {
                return self.swap_partner(source, i);
            }
            let right = other.col + other.span();
            if col < right && other.col < end {
                return Err("Room footprints overlap");
            }
            aligned |= Some(i) != source && (right == col || end == other.col);
        }
        aligned
            .then_some(None)
            .ok_or("Must touch a room or elevator")
    }

    pub fn preview(&self, source: usize, to: Position) -> Check<Placement> {
        self.eligible(source)?;
        let swap = self.destination(Some(source), self.layout.rooms[source].span(), to)?;
        let step = Placement {
            source,
            from: self.layout.rooms[source].position(),
            to,
            swap,
        };
        validate(&self.layout, step)?;
        Ok(step)
    }

    // Only edges touching another room or elevator can be connected.
    pub fn destinations(&self, source: usize) -> Vec<Placement> {
        if self.eligible(source).is_err() {
            return vec![];
        }
        let width = self.layout.rooms[source].span();
        self.anchors(width)
            .into_iter()
            .filter_map(|pos| self.preview(source, pos).ok())
            .collect()
    }

    fn anchors(&self, width: u16) -> BTreeSet<Position> {
        let mut anchors = BTreeSet::new();
        for r in &self.layout.rooms {
            anchors.insert(r.position());
            anchors.insert((r.row, r.col + r.span()));
            if let Some(col) = r.col.checked_sub(width) {
                anchors.insert((r.row, col));
            }
        }
        anchors
    }

    pub fn storage_sites(&self) -> Vec<Position> {
        self.anchors(3)
            .into_iter()
            .filter(|&pos| self.preview_storage(pos).is_ok())
            .collect()
    }

    pub fn preview_storage(&self, to: Position) -> Check<()> {
        if !self.sandbox {
            return Err("Construction requires a blueprint");
        }
        if self.layout.overlap || !self.layout.obstacles_known {
            return Err("Unresolved footprints or obstacles");
        }
        self.destination(None, 3, to)?;
        let mut layout = self.layout.clone();
        let source = layout.rooms.len();
        append_storage(&mut layout, to);
        validate(
            &layout,
            Placement {
                source,
                from: to,
                to,
                swap: None,
            },
        )
    }

    pub fn build_storage(&mut self, to: Position) -> Check<()> {
        self.commit_action(LayoutAction::BuildStorage(to))
    }

    fn apply(&mut self, step: LayoutAction) -> Check<()> {
        let checked = match step {
            LayoutAction::BuildStorage(to) => {
                self.preview_storage(to)?;
                step
            }
            LayoutAction::Transfer(t) => {
                LayoutAction::Transfer(self.layout.transfer(t.id, t.target)?)
            }
            LayoutAction::Place(p) => LayoutAction::Place(self.preview(p.source, p.to)?),
            LayoutAction::Upgrade(u) => LayoutAction::Upgrade(self.quote(u.index)?),
        };
        if checked != step {
            return Err("Layout changed. Review the action again.");
        }
        self.set(step, false);
        self.done.push(step);
        Ok(())
    }
    fn set(&mut self, action: LayoutAction, reverse: bool) {
        let step = match action {
            LayoutAction::BuildStorage(to) => {
                // Planned rooms are append-only and cannot move. Undo runs in reverse order.
                if reverse {
                    self.layout.rooms.pop();
                } else {
                    append_storage(&mut self.layout, to)
                }
                return;
            }
            LayoutAction::Upgrade(u) => {
                self.layout.rooms[u.index].level = if reverse { u.from } else { u.from + 1 };
                return;
            }
            LayoutAction::Transfer(t) => return self.layout.relocate(t, reverse),
            LayoutAction::Place(p) => p,
        };
        let (from, to) = if reverse {
            (step.to, step.from)
        } else {
            (step.from, step.to)
        };
        let source = &mut self.layout.rooms[step.source];
        (source.row, source.col) = to;
        if let Some(i) = step.swap {
            let other = &mut self.layout.rooms[i];
            (other.row, other.col) = from;
        }
    }
    pub fn commit(&mut self, step: Placement) -> Check<()> {
        self.commit_action(LayoutAction::Place(step))
    }
    pub(crate) fn commit_action(&mut self, step: LayoutAction) -> Check<()> {
        self.apply(step)?;
        self.groups.push((1, None));
        self.undone.clear();
        Ok(())
    }
    pub fn groups(&self) -> impl Iterator<Item = (Option<&str>, &[LayoutAction])> {
        let mut rest = self.actions();
        self.groups.iter().map(move |(size, name)| {
            let (steps, tail) = rest.split_at(*size);
            rest = tail;
            (name.as_deref(), steps)
        })
    }
    pub fn undo(&mut self) -> Check<()> {
        let (size, name) = self.groups.pop().ok_or("Nothing to undo")?;
        let steps = self.done.split_off(self.done.len() - size);
        for &step in steps.iter().rev() {
            self.set(step, true)
        }
        self.undone.push((steps, name));
        Ok(())
    }
    fn replay(
        &mut self,
        steps: &[LayoutAction],
        name: Option<String>,
        budget: Option<u32>,
    ) -> Check<()> {
        if steps.is_empty() {
            return Err("Empty blueprint");
        }
        for &step in steps {
            self.apply(step)?
        }
        if self.spent() > 0 {
            self.balance(budget)?;
        }
        self.groups.push((steps.len(), name));
        Ok(())
    }
    pub fn proposal(&self, steps: &[LayoutAction], budget: Option<u32>) -> Check<Self> {
        let mut branch = Self::new(self.layout.clone());
        branch.sandbox = true;
        for &step in steps {
            branch.commit_action(step)?;
        }
        if branch.spent() > 0 {
            branch.balance(self.balance(budget).ok())?;
        }
        Ok(branch)
    }
    pub fn apply_plan(
        &mut self,
        name: String,
        steps: &[LayoutAction],
        budget: Option<u32>,
    ) -> Check<()> {
        let mut next = self.clone();
        next.replay(steps, Some(name), budget)?;
        next.undone.clear();
        *self = next;
        Ok(())
    }
    pub fn redo(&mut self, budget: Option<u32>) -> Check<()> {
        let mut next = self.clone();
        let (steps, name) = next.undone.pop().ok_or("Nothing to redo")?;
        next.replay(&steps, name, budget)?;
        *self = next;
        Ok(())
    }
    pub fn remove(&mut self, index: usize) -> Check<()> {
        if index >= self.groups.len() {
            return Err("Unknown layout change");
        }
        if index + 1 == self.groups.len() {
            return self.undo();
        }
        let mut next = self.clone();
        next.undone.clear();
        while next.groups.len() > index {
            next.undo()?;
        }
        next.undone.pop();
        while next.can_redo() {
            next.redo(Some(u32::MAX))
                .map_err(|_| "A later placement depends on this change. Undo it first.")?;
        }
        *self = next;
        Ok(())
    }
    pub fn reset(&mut self) {
        self.groups.clear();
        while let Some(step) = self.done.pop() {
            self.set(step, true)
        }
        self.undone.clear();
    }
}

// Coordinates identify builds in the action log. Allocate a local display ID
// outside the imported ID set so roster lookups never alias an existing room.
fn append_storage(layout: &mut Layout, (row, col): Position) {
    let ids: BTreeSet<_> = layout.rooms.iter().map(|r| r.id).collect();
    let id = (0..=u32::MAX).rev().find(|i| !ids.contains(i)).unwrap();
    layout.rooms.push(Room {
        id,
        planned: true,
        kind: "Storage".into(),
        row,
        col,
        merge_level: 1,
        level: 1,
        current_state_name: Some("Planned".into()),
        power: None,
        dwellers: Some(vec![]),
        busy: false,
        conflict: false,
    });
}

fn proposed(room: &Room, i: usize, step: Placement) -> Position {
    if i == step.source {
        step.to
    } else if step.swap == Some(i) {
        step.from
    } else {
        room.position()
    }
}

// Build neighbor links on the final footprint, including the vacated source.
// Only aligned elevator pairs connect floors.
fn validate(layout: &Layout, step: Placement) -> Check<()> {
    let width = usize::from(layout.columns);
    let mut cells = vec![None; width * usize::from(layout.floors)];
    let mut start = None;
    for (i, room) in layout.rooms.iter().enumerate() {
        let (row, col) = proposed(room, i, step);
        let offset = usize::from(row) * width + usize::from(col);
        if room.kind == "Entrance" && start.replace(offset).is_some() {
            return Err("Ambiguous entrance");
        }
        for cell in &mut cells[offset..offset + usize::from(room.span())] {
            if cell.replace(i).is_some() {
                return Err("Room footprints overlap");
            }
        }
    }
    if layout
        .rocks
        .iter()
        .any(|r| cells[usize::from(r.r) * width + usize::from(r.c)].is_some())
    {
        return Err("Rock overlaps a room");
    }
    let entry = start.ok_or("Missing entrance")?;
    check_merges(layout, &cells, width, step)?;
    connected(layout, &cells, width, entry)
}

fn check_merges(
    layout: &Layout,
    cells: &[Option<usize>],
    width: usize,
    step: Placement,
) -> Check<()> {
    for row in cells.chunks(width) {
        for pair in row.windows(2) {
            let [Some(a), Some(b)] = pair else { continue };
            if a == b
                || ![*a, *b]
                    .iter()
                    .any(|&i| i == step.source || Some(i) == step.swap)
            {
                continue;
            }
            let (left, right) = (&layout.rooms[*a], &layout.rooms[*b]);
            if left.kind == right.kind && left.level == right.level {
                return Err("Possible automatic merge");
            }
        }
    }
    Ok(())
}

fn shaft_neighbors<'a>(
    layout: &'a Layout,
    cells: &'a [Option<usize>],
    width: usize,
    i: usize,
) -> impl Iterator<Item = usize> + 'a {
    let elevator = move |j: usize| {
        cells
            .get(j)
            .copied()
            .flatten()
            .is_some_and(|r| layout.rooms[r].kind == "Elevator")
    };
    [i.checked_sub(width), Some(i + width)]
        .into_iter()
        .flatten()
        .filter(move |&j| elevator(i) && elevator(j))
}

fn connected(layout: &Layout, cells: &[Option<usize>], width: usize, entry: usize) -> Check<()> {
    let mut queue = VecDeque::from([entry]);
    let mut seen = vec![false; cells.len()];
    while let Some(i) = queue.pop_front() {
        if seen[i] || cells[i].is_none() {
            continue;
        }
        seen[i] = true;
        if i % width > 0 {
            queue.push_back(i - 1)
        }
        if i % width + 1 < width {
            queue.push_back(i + 1)
        }
        queue.extend(shaft_neighbors(layout, cells, width, i));
    }
    if cells
        .iter()
        .zip(seen)
        .any(|(room, visited)| room.is_some() && !visited)
    {
        return Err("This would disconnect a room or shaft");
    }
    Ok(())
}

impl LayoutDraft {
    pub(crate) fn same_rooms(&self, actual: &Layout) -> bool {
        let positions = |layout: &Layout| {
            layout
                .rooms
                .iter()
                .map(|r| (r.id, r.position(), r.level, r.dwellers.clone()))
                .collect::<BTreeSet<_>>()
        };
        positions(&self.layout) == positions(actual) && self.layout.workers == actual.workers
    }
}

impl crate::Save {
    pub(crate) fn layout_edits(
        &self,
        actions: &[LayoutAction],
        edits: &mut Vec<(std::ops::Range<usize>, String)>,
    ) -> Result<LayoutDraft, crate::Error> {
        use crate::{Error::Verification, object::Object};
        let original = self.layout().ok_or(Verification)?;
        let mut plan = LayoutDraft::new(original.clone());
        for &step in actions {
            plan.apply(step).map_err(|_| Verification)?
        }
        let records = serde_json::from_slice::<Object>(&self.plain)
            .ok()
            .and_then(|r| r.child("vault"))
            .and_then(|v| v.array("rooms"))
            .ok_or(Verification)?;
        let mut by_id = std::collections::BTreeMap::new();
        for record in records {
            let obj: Object = serde_json::from_str(record.get()).map_err(|_| Verification)?;
            let id: u32 = serde_json::from_str(obj.raw("deserializeID").ok_or(Verification)?)
                .map_err(|_| Verification)?;
            by_id.insert(id, obj);
        }
        self.assignment_edits(&original, &plan.layout, &by_id, edits)?;
        for (old, new) in original.rooms.iter().zip(&plan.layout.rooms) {
            if old.position() == new.position() && old.level == new.level {
                continue;
            }
            let obj = by_id.get(&old.id).ok_or(Verification)?;
            for (field, before, value) in [
                ("row", old.row, new.row),
                ("col", old.col, new.col),
                ("level", old.level, new.level),
            ] {
                if before == value {
                    continue;
                }
                let token = obj.raw(field).ok_or(Verification)?;
                let start = token.as_ptr() as usize - self.plain.as_ptr() as usize;
                edits.push((start..start + token.len(), value.to_string()));
            }
        }
        Ok(plan)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> LayoutDraft {
        LayoutDraft::new(
            crate::Save::open(include_bytes!("../tests/demo.b64"))
                .unwrap()
                .layout()
                .unwrap(),
        )
    }
    fn at(d: &LayoutDraft, pos: Position) -> usize {
        d.layout
            .rooms
            .iter()
            .position(|r| r.position() == pos)
            .unwrap()
    }

    #[test]
    fn construction_is_local_and_reversible() {
        let mut live = demo();
        let site = (2, 22);
        assert!(live.build_storage(site).is_err());
        let mut d = live.proposal(&[], None).unwrap();
        assert_eq!(d.storage_sites(), [(2, 0), (2, 16), site, (3, 6)]);
        d.build_storage(site).unwrap();
        let index = at(&d, site);
        let room = &d.layout.rooms[index];
        assert!(room.planned && room.power.is_none());
        assert_eq!((room.span(), room.level), (3, 1));
        assert!(d.quote(index).is_err());
        assert!(d.layout.transfer(3, index).is_err());
        assert_eq!(d.spent(), 0);
        let steps = d.actions().to_vec();
        assert!(d.build_storage(site).is_err());
        d.undo().unwrap();
        assert!(live.same_rooms(d.layout()));
        assert!(d.build_storage((2, 19)).is_err());
        assert!(d.can_redo());
        d.redo(None).unwrap();
        assert_eq!(steps, d.actions());
        d.build_storage((2, 0)).unwrap();
        let copy = live.proposal(d.actions(), None).unwrap();
        assert!(copy.same_rooms(d.layout()));
        d.reset();
        assert!(live.same_rooms(d.layout()));
    }

    #[test]
    fn structural_plans_cannot_reach_save_writer() {
        let mut live = demo();
        let lab = at(&live, (2, 10));
        let mut d = live.proposal(&[], Some(5000)).unwrap();
        d.upgrade(d.quote(lab).unwrap(), Some(5000)).unwrap();
        d.build_storage((2, 22)).unwrap();
        assert!(
            live.apply_plan("Mixed".into(), d.actions(), Some(5000))
                .is_err()
        );
        assert!(live.actions().is_empty());
        assert_eq!(live.layout.rooms[lab].level, 2);
        let save = crate::Save::open(include_bytes!("../tests/demo.b64")).unwrap();
        assert!(
            save.build_copy(
                &Default::default(),
                &Default::default(),
                &Default::default(),
                d.actions()
            )
            .is_err()
        );
    }

    #[test]
    fn construction_rejects_unsafe_sites() {
        let mut d = demo().proposal(&[], None).unwrap();
        for pos in [(0, 0), (2, u16::MAX), (4, 1), (3, 3), (2, 10), (2, 19)] {
            assert!(d.build_storage(pos).is_err());
        }
        let i = at(&d, (2, 10));
        d.layout.rooms[i].kind = "Storage".into();
        d.layout.rooms[i].level = 1;
        assert_eq!(d.preview_storage((2, 16)), Err("Possible automatic merge"));
        d.layout.obstacles_known = false;
        assert!(d.storage_sites().is_empty());
        d.layout.obstacles_known = true;
        d.layout.rooms.retain(|r| r.kind != "Entrance");
        assert_eq!(d.preview_storage((2, 22)), Err("Missing entrance"));
        assert!(d.actions().is_empty());
    }

    #[test]
    fn blueprint_replays_atomically_above_existing_edits() {
        let mut d = demo();
        let lab = at(&d, (2, 10));
        d.commit(d.preview(lab, (3, 3)).unwrap()).unwrap();
        let original = d.actions().to_vec();
        let mut branch = d.proposal(&[], Some(5000)).unwrap();
        branch
            .upgrade(branch.quote(lab).unwrap(), Some(5000))
            .unwrap();
        branch
            .assign(branch.layout().transfer(3, lab).unwrap())
            .unwrap();
        let steps = branch.actions();
        let mut bad = steps.to_vec();
        bad.push(steps[0]);
        assert!(d.apply_plan("Bad".into(), &bad, Some(5000)).is_err());
        assert!(d.apply_plan("Over".into(), steps, Some(4499)).is_err());
        assert_eq!(d.actions(), original);
        assert_eq!(d.layout().rooms[lab].level, 2);
        d.apply_plan("Alpha".into(), steps, Some(5000)).unwrap();
        assert_eq!(d.groups().count(), 2);
        assert_eq!(d.groups().last().unwrap(), (Some("Alpha"), steps));
        d.undo().unwrap();
        assert_eq!(d.actions(), original);
        assert_eq!(d.layout().rooms[lab].position(), (3, 3));
        assert!(d.redo(Some(4499)).is_err());
        assert_eq!(d.actions(), original);
        d.redo(Some(5000)).unwrap();
        assert!(d.remove(0).is_err());
        d.remove(1).unwrap();
        assert_eq!(d.actions(), original);
    }

    #[test]
    fn encrypted_preview_preserves_unrelated_data() {
        let save = crate::Save::open(include_bytes!("../tests/demo.b64")).unwrap();
        let mut d = demo();
        let lab = at(&d, (2, 10));
        d.commit(d.preview(lab, (3, 3)).unwrap()).unwrap();
        d.commit(d.preview(lab, (3, 19)).unwrap()).unwrap();
        let changes = [(crate::Resource::Caps, "42".to_owned())]
            .into_iter()
            .collect();
        let copy = save
            .build_copy(
                &changes,
                &Default::default(),
                &Default::default(),
                d.actions(),
            )
            .unwrap();
        let reopened = crate::Save::open(&copy.file).unwrap();
        let mut expected: serde_json::Value = serde_json::from_slice(&save.plain).unwrap();
        expected["vault"]["storage"]["resources"]["Nuka"] = 42.into();
        let rooms = &mut expected["vault"]["rooms"];
        rooms[7]["row"] = 3.into();
        rooms[7]["col"] = 19.into();
        rooms[9]["col"] = 3.into();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&reopened.plain).unwrap(),
            expected
        );
        assert_eq!(
            save.export(None).unwrap().file,
            include_bytes!("../tests/demo.b64")
        );
    }

    #[test]
    fn moves_swaps_and_history() {
        let mut d = demo();
        let lab = at(&d, (2, 10));
        let storage = at(&d, (3, 19));
        let first = d.preview(lab, (3, 3)).unwrap();
        assert_eq!(first.swap, None);
        d.commit(first).unwrap();
        let second = d.preview(lab, (3, 19)).unwrap();
        assert_eq!(second.swap, Some(storage));
        d.commit(second).unwrap();
        assert_eq!(at(&d, (3, 3)), storage);
        assert!(d.remove(0).is_err());
        assert_eq!(
            d.actions(),
            [LayoutAction::Place(first), LayoutAction::Place(second)]
        );
        d.undo().unwrap();
        assert_eq!(at(&d, (3, 3)), lab);
        d.redo(None).unwrap();
        assert_eq!(at(&d, (3, 19)), lab);
        d.undo().unwrap();
        d.commit(d.preview(lab, (2, 10)).unwrap()).unwrap();
        assert!(!d.can_redo());
        d.reset();
        assert_eq!(at(&d, (2, 10)), lab);
        assert_eq!(at(&d, (3, 19)), storage);
        assert!(d.actions().is_empty());
    }
    #[test]
    fn blocks_unsafe_placements() {
        let mut d = demo();
        let lab = at(&d, (2, 10));
        for pos in [(0, 3), (0, 9), (1, 0)] {
            assert!(d.eligible(at(&d, pos)).is_err())
        }
        for pos in [
            (0, 0),
            (2, 19),
            (0, 10),
            (1, 19),
            (3, 8),
            (3, 25),
            (4, 3),
            (0, u16::MAX),
        ] {
            assert!(d.preview(lab, pos).is_err(), "{pos:?}");
        }
        let step = d.preview(lab, (3, 3)).unwrap();
        d.layout.rooms[lab].busy = true;
        assert!(d.commit(step).is_err());
        assert!(d.actions().is_empty());
        d.layout.rooms[lab].busy = false;
        d.layout.rocks.clear();
        // An isolated room on the far left remains unreachable even with a valid destination.
        let mut isolated = d.layout.rooms[lab].clone();
        isolated.col = 0;
        isolated.row = 3;
        isolated.merge_level = 1;
        isolated.kind = "Storage".into();
        d.layout.rooms.push(isolated);
        assert!(d.preview(lab, (0, 19)).unwrap_err().contains("disconnect"));
        let last = d.layout.rooms.last_mut().unwrap();
        last.kind = "ScienceLab".into();
        assert!(d.preview(lab, (3, 3)).unwrap_err().contains("merge"));
    }
}
