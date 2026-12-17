mod planner;
mod plans;
mod staff;
pub use planner::Planner;
mod tools;
pub use tools::{COMMANDS, Tools};

use crate::{
    audio::{Cue, play},
    roster::People,
};
use leptos::prelude::*;
use vault_core::{Layout, Room};

fn label(kind: &str) -> &str {
    match kind {
        "LivingQuarters" => "Quarters",
        "Geothermal" => "Power",
        "WaterPlant" => "Water",
        "Cafeteria" => "Diner",
        "ScienceLab" => "Science lab",
        _ => kind,
    }
}

// Small monochrome symbols on a 16-unit grid.
fn symbol(kind: &str) -> &'static str {
    match kind {
        "Elevator" => "M4 6L8 2L12 6M4 10L8 14L12 10",
        "Entrance" => "M5 2H11L14 5V11L11 14H5L2 11V5ZM6 6H10V10H6Z",
        "Geothermal" => "M9 1L3 9H8L7 15L13 7H8Z",
        "WaterPlant" => "M8 1L3 9V12L6 15H10L13 12V9ZM6 10V12H8",
        "LivingQuarters" => "M1 3V14M1 11H15V14M4 7H5M8 10V7H13L15 9V11",
        "Cafeteria" => "M2 1V6L5 8L8 6V1M5 1V15M13 1L11 8H13M13 1V15",
        "Medbay" => "M6 2H10V6H14V10H10V14H6V10H2V6H6Z",
        "ScienceLab" => "M5 2H11M6 2V7L2 14H14L10 7V2M5 10H11",
        _ => "M2 3H14V13H2ZM2 6H14M6 9H10",
    }
}

fn inspector(
    room: &Room,
    people: People,
    tab: RwSignal<&'static str>,
    plan: Planner,
) -> impl IntoView + use<> {
    let production = room.job().is_some();
    let residents = room.dwellers.as_ref().map(|ids| {
        ids.iter()
            .map(|&id| {
                let name = people.roster.with_value(|r| r.get(&id).map(|p| p.name()));
                match name {
                    Some(_) => view! {<button draggable=production.to_string()
                        on:dragstart=move |_|{plan.cancel();plan.dragging.set(Some(id))}
                        on:dragend=move |_|plan.dragging.set(None)
                        on:click=move |_|{
                        play(Cue::Select);
                        people.search.set(String::new());
                        people.selected.set(Some(id));
                        tab.set("Dwellers");
                    }>{move||staff::name(people,id)}" →"</button>}
                    .into_any(),
                    None => view! {<span>{format!("Unknown #{id}")}</span>}.into_any(),
                }
            })
            .collect_view()
    });
    let assigned = room.dwellers.as_ref().map_or_else(
        || "Unavailable".into(),
        |ids| {
            room.job().map_or_else(
                || ids.len().to_string(),
                |(_, max)| format!("{} / {max}", ids.len()),
            )
        },
    );
    view! {
        <small>{if room.planned{"BLUEPRINT / NEW".into()}else{format!("ROOM / {:03}",room.id)}}</small>
        <h3>{label(&room.kind).to_owned()}</h3>
        <dl>
        <dt>"Floor"</dt><dd>{format!("{:02}",room.row)}</dd>
        <dt>"Column"</dt><dd>{room.col}</dd>
        <dt>"Level"</dt><dd>{room.level}</dd>
        <dt>"Sections"</dt><dd>{room.merge_level}</dd>
        <dt>"Power"</dt><dd>{room.power_label()}</dd>
        {room.planned.then_some(view!{<dt>"Capacity"</dt><dd>"Unknown"</dd>})}
        <dt>"State"</dt><dd>{room.current_state_name.clone().unwrap_or_else(||"Unknown".into())}</dd>
        <dt>"Assigned"</dt><dd>{assigned}</dd>
        </dl>
        <div class="assigned">{residents}
            {room.dwellers.as_ref().is_some_and(Vec::is_empty).then_some(view!{<span>"No dwellers assigned"</span>})}
        </div>
    }
}

#[derive(Clone, Copy)]
struct Selection {
    plan: Planner,
    rooms: StoredValue<Vec<Room>>,
    tools: Tools,
    index: RwSignal<usize>,
    recenter: Trigger,
    matches: Memo<Vec<bool>>,
    active: Memo<Option<usize>>,
}

impl Selection {
    fn new(tools: Tools, rooms: StoredValue<Vec<Room>>, plan: Planner) -> Self {
        let index = plan.index;
        let matches = Memo::new(move |_| {
            let filter = tools.filters.get();
            let inspect = tools.target.get().is_some();
            rooms.with_value(|rs| {
                rs.iter()
                    .map(|r| inspect || filter.matches(r))
                    .collect::<Vec<_>>()
            })
        });
        let active = Memo::new(move |_| {
            let chosen = tools.target.get().unwrap_or_else(|| index.get());
            matches.with(|flags| {
                if flags.get(chosen) == Some(&true) {
                    Some(chosen)
                } else {
                    flags.iter().position(|v| *v)
                }
            })
        });
        Self {
            plan,
            rooms,
            tools,
            index,
            recenter: Trigger::new(),
            matches,
            active,
        }
    }
    fn choose(self, i: usize) {
        self.plan.cancel();
        play(Cue::Select);
        if self.tools.target.get_untracked().is_some() {
            self.tools.target.set(Some(i))
        } else {
            self.index.set(i)
        }
    }
}

fn tile(room: &Room, index: usize, selection: Selection, people: People) -> impl IntoView + use<> {
    let name = if room.planned {
        "+ Storage".to_owned()
    } else {
        label(&room.kind).to_owned()
    };
    let position = format!("Floor {:02} · Col {}", room.row, room.col);
    let title = format!("{name} · {position} · Level {}", room.level);
    let place = format!(
        "grid-area:{} / {} / span 1 / span {}",
        room.row + 1,
        room.col + 2,
        room.span()
    );
    let reading = Memo::new(move |_| {
        selection
            .rooms
            .with_value(|rooms| selection.tools.overlay.get().reading(&rooms[index], people))
    });
    let plan = selection.plan;
    let draggable = plan.draft.with_untracked(|d| d.eligible(index).is_ok());
    let pos = room.position();
    let excluded = move || !selection.matches.with(|m| m[index]) && plan.source.get().is_none();
    view! {
        <button class="chamber" class:planned=room.planned class:shaft=room.kind=="Elevator" style=place
            class:excluded=excluded disabled=excluded data-tone=move||reading.with(|v|v.0)
            aria-label=move||format!("{title} · {}",reading.with(|v|v.1.clone())) aria-pressed=move||(selection.active.get()==Some(index)).to_string()
            draggable=draggable.to_string()
            on:dragstart=move |ev|if draggable{plan.start(index)}else{ev.prevent_default()}
            class:can-assign=move||plan.dragging.get().is_some_and(|id|plan.draft.with(|d|d.layout().transfer(id,index).is_ok()))
            on:drop=move|ev|{
                ev.prevent_default();
                if let Some(id)=plan.dragging.get_untracked(){plan.offer(id,index)}else{plan.propose(pos)}
            }
            on:click=move |_|if plan.source.get_untracked().is_some()||plan.building.get_untracked(){plan.propose(pos)}else{selection.choose(index)}>
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d=symbol(&room.kind)/></svg>
            <b>{name}</b><span>{position}</span><em>{move||reading.with(|v|v.1.clone())}</em>
        </button>
    }
}

fn diagnostics(data: &Layout, people: People, selection: Selection) -> impl IntoView + use<> {
    let tools = selection.tools;
    let findings = people.roster.with_value(|roster| data.diagnostics(roster));
    let total = findings.len();
    let rows = findings
        .into_iter()
        .map(|(i, reason)| {
            let room = &data.rooms[i];
            let caption = format!(
                "{} · F{:02} / C{:02}",
                label(&room.kind),
                room.row,
                room.col
            );
            view! {<button on:click=move |_|{
                play(Cue::Select);
                tools.report.set(false);
                tools.target.set(Some(i));
                selection.recenter.notify();
            }><b>{reason}</b><span>{caption}" →"</span></button>}
        })
        .collect_view();
    view! {
        <section aria-label="Vault diagnostics" class="diagnostics" hidden=move||!tools.report.get()>
            <h3>{format!("Vault diagnostics · {total} findings")}</h3>
            <p>"All rooms · Recorded power and assignment references"</p>
            {rows}
        </section>
        <button class="return-results" hidden=move||tools.target.get().is_none()
            on:click=move |_|{play(Cue::Select);tools.target.set(None);selection.recenter.notify()}>"← Back to results"</button>
    }
}

fn minimap(data: &Layout, selection: Selection) -> impl IntoView + use<> {
    let columns = data.columns;
    let tiles = data
        .rooms
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let name = format!("Locate {} F{} C{}", label(&r.kind), r.row, r.col);
            let place = format!(
                "grid-area:{} / {} / span 1 / span {}",
                r.row + 1,
                r.col + 1,
                r.span()
            );
            view! {<button style=place aria-label=name.clone() title=name tabindex="-1"
            disabled=move||!selection.matches.with(|m|m[i])
            aria-pressed=move||(selection.active.get()==Some(i)).to_string()
            on:click=move |_|{selection.choose(i);selection.recenter.notify()}></button>}
        })
        .collect_view();
    view! {<div class="mini" aria-label="Minimap" role="group" style=format!("--cols:{columns}")>{tiles}</div>}
}

pub fn panel(
    plan: Planner,
    people: People,
    tab: RwSignal<&'static str>,
    tools: Tools,
) -> impl IntoView {
    let key = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" {
            plan.cancel();
            plan.book.clear_prompt()
        }
    });
    on_cleanup(move || key.remove());
    Effect::new(move || {
        if tab.get() != "Layout" {
            plan.cancel();
        }
    });
    Effect::new(move || {
        tools.filters.track();
        tools.target.track();
        plan.cancel();
    });
    let map = move || {
        let editor = plan.editor();
        editor
            .draft
            .with(|d| render(d.layout().clone(), people, tab, tools, editor))
    };
    view! {{plans::panel(plan)}{map}}
}

fn restore_viewport(plan: Planner, viewport: NodeRef<leptos::html::Div>, center: impl FnOnce()) {
    let Some((x, y)) = plan.book.pan.get_value() else {
        return center();
    };
    plan.book.pan.set_value(None);
    request_animation_frame(move || {
        if let Some(el) = viewport.try_get_untracked().flatten() {
            el.set_scroll_left(x);
            el.set_scroll_top(y);
        }
    })
}

fn render(
    data: Layout,
    people: People,
    tab: RwSignal<&'static str>,
    tools: Tools,
    plan: Planner,
) -> impl IntoView + use<> {
    let rooms = StoredValue::new(data.rooms.clone());
    let selection = Selection::new(tools, rooms, plan);
    let count = Memo::new(move |_| selection.matches.with(|m| m.iter().filter(|v| **v).count()));
    let controls = tools.controls(&data.rooms, count);
    let report = diagnostics(&data, people, selection);
    let mini = (!data.overlap).then(|| minimap(&data, selection));
    let list = plan.list;
    let scale = plan.scale;
    let columns = data.columns;
    let summary = format!("{} floors / {} rooms", data.floors, data.rooms.len());
    let floors=(0..data.floors).map(|row|view!{
        <span class="floor-no" style=format!("grid-area:{} / 1",row+1)>{format!("{row:02}")}</span>
    }).collect_view();
    let rocks=data.rocks.iter().map(|rock|view!{
        <span class="rock" title="Rock" style=format!("grid-area:{} / {}",rock.r+1,rock.c+2)>"◆"</span>
    }).collect_view();
    let mut order: Vec<_> = data.rooms.iter().enumerate().collect();
    order.sort_by_key(|(_, room)| room.position());
    let tiles = order
        .into_iter()
        .map(|(i, r)| tile(r, i, selection, people))
        .collect_view();
    let details = move || {
        selection
            .active
            .get()
            .map(|i| rooms.with_value(|rooms| inspector(&rooms[i], people, tab, plan)))
    };
    let listing = move || data.overlap || (list.get() && tools.target.get().is_none());
    let viewport = NodeRef::<leptos::html::Div>::new();
    let center = move || {
        request_animation_frame(move || {
            // Undo can replace the panel before this animation frame runs.
            if viewport.is_disposed() {
                return;
            }
            let Some(el) = viewport.get() else { return };
            let Ok(Some(active)) = el.query_selector("[aria-pressed=true]") else {
                return;
            };
            let map = el.get_bounding_client_rect();
            let tile = active.get_bounding_client_rect();
            el.set_scroll_left(
                el.scroll_left() + (tile.x() - map.x() + (tile.width() - map.width()) / 2.) as i32,
            );
            el.set_scroll_top(
                el.scroll_top() + (tile.y() - map.y() + (tile.height() - map.height()) / 2.) as i32,
            );
        });
    };
    Effect::new(move |_| {
        // Selecting a visible room should leave the user’s pan position intact.
        selection.recenter.track();
        tools.filters.track();
        tab.track();
        if tab.get_untracked() == "Layout" {
            restore_viewport(plan, viewport, center);
        }
    });
    let sizing = move || {
        let width = [18, 26, 36, 46, 56][scale.get()];
        format!("--cols:{columns};--unit:{width}px")
    };
    view! {
        <div class="map-tools">
            <div><small>"VAULT SCHEMATIC"</small><h3>{summary}</h3></div>
            <div>
                <button aria-expanded=move||tools.report.get().to_string()
                    on:click=move |_|{play(Cue::Select);tools.report.update(|v|*v = !*v)}>"Scan vault"</button>
                <button aria-label="Zoom out" disabled=move||listing()||scale.get()==0
                    on:click=move |_|{play(Cue::Select);scale.update(|v|*v-=1);center()}>"−"</button>
                <button aria-label="Zoom in" disabled=move||listing()||scale.get()==4
                    on:click=move |_|{play(Cue::Select);scale.update(|v|*v+=1);center()}>"+"</button>
                <button aria-pressed=move||(!listing()).to_string() disabled=data.overlap
                    on:click=move |_|{play(Cue::Select);list.set(false);center()}>"Map"</button>
                <button aria-pressed=move||listing().to_string()
                    on:click=move |_|{play(Cue::Select);tools.target.set(None);list.set(true);center()}>"List"</button>
            </div>
        </div>
        {controls}{report}
        <p hidden=move||count.get()!=0>"No matching rooms. Change the filters or choose Clear."</p>
        {data.overlap.then_some(view!{<p>"Room footprints overlap in this schematic. List view only."</p>})}
        <div inert=move||plan.book.before.get()>{planner::toolbar(selection)}</div>
        <div class="blueprint" hidden=move||count.get()==0&&!plan.building.get()>
            <div class="viewport" node_ref=viewport tabindex="0" role="region" aria-label="Vault rooms">
                <div class="floors" on:click=move|ev|plan.blank(&ev)
                    on:dragover=move|ev|if plan.source.get_untracked().is_some()||plan.dragging.get_untracked().is_some(){ev.prevent_default()}
                    on:drop=move|ev|{ev.prevent_default();plan.blank(&ev)}
                    class:layered=move||tools.overlay.get()!=tools::Overlay::Off class:listing=move||listing() class:compact=move||scale.get()==0 style=sizing>
                    {floors}{rocks}{tiles}{planner::targets(plan)}{planner::build_targets(plan)}
                </div>
            </div>
            <section class="inspector" aria-label="Room inspector"><div aria-live="polite">{details}</div>{mini}</section>
        </div>
        <div inert=move||plan.book.before.get()>{staff::panel(selection,people)}</div>
        <p class="note">"Preview only · Layout changes cannot be downloaded yet · ◆ Rock"</p>
    }
}
