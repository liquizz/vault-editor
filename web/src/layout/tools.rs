use super::{Cue, label, play};
use leptos::prelude::*;
use std::collections::BTreeSet;
use vault_core::Room;

pub const COMMANDS: &[&str] = &[
    "scan vault",
    "find diner",
    "overlay staffing",
    "overlay power",
    "overlay level",
    "overlay fit",
    "overlay off",
    "undo",
    "redo",
    "blueprint save Alpha",
];

#[derive(Clone, Default, PartialEq)]
pub(super) struct Filters {
    query: String,
    floor: String,
    level: String,
    occupancy: String,
}

impl Filters {
    pub fn matches(&self, room: &Room) -> bool {
        let term = self.query.trim().to_ascii_lowercase();
        let kind = label(&room.kind).to_ascii_lowercase();
        let occupancy = match &room.dwellers {
            None => "Unknown",
            Some(ids) if ids.is_empty() => "Empty",
            Some(_) => "Occupied",
        };
        (kind.contains(&term) || room.kind.to_ascii_lowercase().contains(&term))
            && (self.floor.is_empty() || self.floor == room.row.to_string())
            && (self.level.is_empty() || self.level == room.level.to_string())
            && (self.occupancy.is_empty() || self.occupancy == occupancy)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Overlay {
    Off,
    Power,
    Staffing,
    Fit,
    Level,
}

impl Overlay {
    fn legend(self) -> &'static str {
        match self {
            Self::Off => "Room overview",
            Self::Fit => "Average base SPECIAL for the room · Brighter = higher · ? = unknown",
            Self::Power => "On · Stripes = off · ? = unknown",
            Self::Staffing => "Assigned count · Stripes = empty · ? = unknown",
            Self::Level => "Room level · Brighter shading = higher level (up to 3)",
        }
    }
    pub fn reading(self, room: &Room, people: super::People) -> (&'static str, String) {
        let count = room.dwellers.as_ref().map(Vec::len);
        match self {
            Self::Fit => super::staff::fit(room, people),
            Self::Off if room.planned => ("", "L1 · New".into()),
            Self::Off => (
                "",
                format!(
                    "L{}{}",
                    room.level,
                    count
                        .map(|n| format!(" · {n} assigned"))
                        .unwrap_or_default()
                ),
            ),
            Self::Power => match room.power {
                None => ("unknown", "? Power".into()),
                Some(false) => ("low", "Power off".into()),
                Some(true) => ("high", "Power on".into()),
            },
            Self::Staffing => match count {
                None => ("unknown", "? Assigned".into()),
                Some(0) => ("low", "Empty".into()),
                Some(n) => ("high", format!("{n} assigned")),
            },
            Self::Level => (
                match room.level {
                    0 | 1 => "base",
                    2 => "mid",
                    _ => "high",
                },
                format!("Level {}", room.level),
            ),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Tools {
    pub(super) filters: RwSignal<Filters>,
    pub(super) overlay: RwSignal<Overlay>,
    pub(super) report: RwSignal<bool>,
    pub(super) target: RwSignal<Option<usize>>,
}
impl Tools {
    pub fn new() -> Self {
        Self {
            filters: RwSignal::new(Filters::default()),
            overlay: RwSignal::new(Overlay::Off),
            report: RwSignal::new(false),
            target: RwSignal::new(None),
        }
    }
    pub fn run(self, cmd: &str) {
        self.report.set(cmd == "scan vault");
        if let Some(query) = cmd.strip_prefix("find ") {
            self.target.set(None);
            self.filters.set(Filters {
                query: query.trim().into(),
                ..Default::default()
            });
        }
        if let Some(layer) = cmd.strip_prefix("overlay ") {
            self.overlay.set(match layer {
                "power" => Overlay::Power,
                "fit" => Overlay::Fit,
                "level" => Overlay::Level,
                "staffing" => Overlay::Staffing,
                _ => Overlay::Off,
            });
        }
    }

    pub(super) fn controls(self, rooms: &[Room], count: Memo<usize>) -> impl IntoView + use<> {
        let rooms_len = rooms.len();
        let floors = rooms.iter().map(|r| r.row).collect::<BTreeSet<_>>();
        let levels = rooms.iter().map(|r| r.level).collect::<BTreeSet<_>>();
        let filters = self.filters;
        let overlay = self.overlay;
        let layers = [
            ("Normal", Overlay::Off),
            ("Power", Overlay::Power),
            ("Staffing", Overlay::Staffing),
            ("Level", Overlay::Level),
            ("Fit", Overlay::Fit),
        ];
        let options = layers
            .into_iter()
            .map(|(name, mode)| {
                view! {
                    <button aria-pressed=move||(overlay.get()==mode).to_string()
                        on:click=move |_|{play(Cue::Select);overlay.set(mode)}>{name}</button>
                }
            })
            .collect_view();
        let clear_target = move || self.target.set(None);
        view! {
            <div class="room-filters">
                <input type="search" aria-label="Search rooms" placeholder="Find room type" prop:value=move||filters.with(|f|f.query.clone())
                    on:input=move|ev|{clear_target();filters.update(|f|f.query=event_target_value(&ev))}/>
                <select aria-label="Floor" prop:value=move||filters.with(|f|f.floor.clone())
                    on:change=move|ev|{play(Cue::Select);clear_target();filters.update(|f|f.floor=event_target_value(&ev))}>
                    <option value="">"All floors"</option>
                    {floors.into_iter().map(|n|view!{<option value=n.to_string()>{format!("Floor {n:02}")}</option>}).collect_view()}
                </select>
                <select aria-label="Room level" prop:value=move||filters.with(|f|f.level.clone())
                    on:change=move|ev|{play(Cue::Select);clear_target();filters.update(|f|f.level=event_target_value(&ev))}>
                    <option value="">"All levels"</option>
                    {levels.into_iter().map(|n|view!{<option value=n.to_string()>{format!("Level {n}")}</option>}).collect_view()}
                </select>
                <select aria-label="Occupancy" prop:value=move||filters.with(|f|f.occupancy.clone())
                    on:change=move|ev|{play(Cue::Select);clear_target();filters.update(|f|f.occupancy=event_target_value(&ev))}>
                    <option value="">"All staffing"</option>
                    <option>"Occupied"</option><option>"Empty"</option><option>"Unknown"</option>
                </select>
                <button on:click=move |_|{play(Cue::Select);clear_target();filters.set(Filters::default())}>"Clear"</button>
            </div>
            <div class="layers" role="group" aria-label="Room overlays">{options}
                <small role="status">{move||format!("{} / {} rooms",count.get(),rooms_len)}</small>
            </div>
            <div class="legend">{move||overlay.get().legend()}</div>
        }
    }
}
