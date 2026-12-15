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

fn inspector(room: &Room, people: People, tab: RwSignal<&'static str>) -> impl IntoView + use<> {
    let residents = room.dwellers.as_ref().map(|ids| {
        ids.iter()
            .map(|&id| {
                let name = people.roster.with_value(|r| r.get(&id).map(|p| p.name()));
                match name {
                    Some(name) => view! {<button on:click=move |_|{
                        play(Cue::Select);
                        people.search.set(String::new());
                        people.selected.set(Some(id));
                        tab.set("Dwellers");
                    }>{name}" →"</button>}
                    .into_any(),
                    None => view! {<span>{format!("Unknown #{id}")}</span>}.into_any(),
                }
            })
            .collect_view()
    });
    let assigned = room
        .dwellers
        .as_ref()
        .map_or_else(|| "Unavailable".into(), |ids| ids.len().to_string());
    view! {
        <small>{format!("ROOM / {:03}",room.id)}</small>
        <h3>{label(&room.kind).to_owned()}</h3>
        <dl>
        <dt>"Floor"</dt><dd>{format!("{:02}",room.row)}</dd>
        <dt>"Column"</dt><dd>{room.col}</dd>
        <dt>"Level"</dt><dd>{room.level}</dd>
        <dt>"Sections"</dt><dd>{room.merge_level}</dd>
        <dt>"State"</dt><dd>{room.current_state_name.clone().unwrap_or_else(||"Unknown".into())}</dd>
        <dt>"Assigned"</dt><dd>{assigned}</dd>
        </dl>
        <div class="assigned">{residents}</div>
    }
}

fn tile(room: &Room, index: usize, selected: RwSignal<usize>) -> impl IntoView + use<> {
    let name = label(&room.kind).to_owned();
    let position = format!("Floor {:02} · Col {}", room.row, room.col);
    let title = format!("{name} · {position} · Level {}", room.level);
    let place = format!(
        "grid-area:{} / {} / span 1 / span {}",
        room.row + 1,
        room.col + 2,
        room.span()
    );
    let count = room
        .dwellers
        .as_ref()
        .map(|ids| format!(" · {} assigned", ids.len()))
        .unwrap_or_default();
    view! {
        <button class="chamber" class:shaft=room.kind=="Elevator" style=place
            aria-label=title.clone() title=title aria-pressed=move||(selected.get()==index).to_string()
            on:click=move |_|{play(Cue::Select);selected.set(index)}>
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d=symbol(&room.kind)/></svg>
            <b>{name}</b><span>{position}</span><em>{format!("L{}{count}",room.level)}</em>
        </button>
    }
}

pub fn panel(data: Layout, people: People, tab: RwSignal<&'static str>) -> impl IntoView + use<> {
    let selected = RwSignal::new(0usize);
    let list = RwSignal::new(data.overlap);
    let scale = RwSignal::new(1usize);
    let columns = data.columns;
    let summary = format!("{} floors / {} rooms", data.floors, data.rooms.len());
    let floors=(0..data.floors).map(|row|view!{
        <span class="floor-no" style=format!("grid-area:{} / 1",row+1)>{format!("{row:02}")}</span>
    }).collect_view();
    let rocks=data.rocks.iter().map(|rock|view!{
        <span class="rock" title="Rock" style=format!("grid-area:{} / {}",rock.r+1,rock.c+2)>"◆"</span>
    }).collect_view();
    let tiles = data
        .rooms
        .iter()
        .enumerate()
        .map(|(i, r)| tile(r, i, selected))
        .collect_view();
    let rooms = StoredValue::new(data.rooms);
    let details = move || rooms.with_value(|rooms| inspector(&rooms[selected.get()], people, tab));
    let viewport = NodeRef::<leptos::html::Div>::new();
    let center = move || {
        request_animation_frame(move || {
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
    let sizing = move || {
        let width = [18, 26, 36, 46, 56][scale.get()];
        format!("--cols:{columns};--unit:{width}px")
    };
    view! {
        <div class="map-tools">
            <div><small>"VAULT SCHEMATIC"</small><h3>{summary}</h3></div>
            <div>
                <button aria-label="Zoom out" disabled=move||list.get()||scale.get()==0
                    on:click=move |_|{play(Cue::Select);scale.update(|v|*v-=1);center()}>"−"</button>
                <button aria-label="Zoom in" disabled=move||list.get()||scale.get()==4
                    on:click=move |_|{play(Cue::Select);scale.update(|v|*v+=1);center()}>"+"</button>
                <button aria-pressed=move||(!list.get()).to_string() disabled=data.overlap
                    on:click=move |_|{play(Cue::Select);list.set(false);center()}>"Map"</button>
                <button aria-pressed=move||list.get().to_string()
                    on:click=move |_|{play(Cue::Select);list.set(true);center()}>"List"</button>
            </div>
        </div>
        {data.overlap.then_some(view!{<p>"Room footprints overlap in this schematic. List view only."</p>})}
        <div class="blueprint">
            <div class="viewport" node_ref=viewport tabindex="0" role="region" aria-label="Vault rooms">
                <div class="floors" class:listing=move||list.get() class:compact=move||scale.get()==0 style=sizing>
                    {floors}{rocks}{tiles}
                </div>
            </div>
            <section class="inspector" aria-label="Room inspector" aria-live="polite">{details}</section>
        </div>
        <p class="note">"Read-only · Approximate widths · ◆ Rock · Select a room to inspect it."</p>
    }
}
