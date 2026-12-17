use super::{People, Selection, label, planner::Planner};
use leptos::prelude::*;
use vault_core::{Layout, Room, Transfer};

pub(super) fn name(people: People, id: u32) -> String {
    people.roster.with_value(|r| {
        people.drafts.with(|d| {
            r.get(&id)
                .map(|p| p.draft_name(d))
                .unwrap_or_else(|| format!("Unknown #{id}"))
        })
    })
}

fn score(people: People, id: u32, stat: &'static str) -> Option<u8> {
    people
        .roster
        .with_value(|r| people.drafts.with(|d| r.get(&id)?.rating(stat, d)))
}

pub(super) fn fit(room: &Room, people: People) -> (&'static str, String) {
    let Some((stat, _)) = room.job() else {
        return ("base", "N/A".into());
    };
    let Some(ids) = room.dwellers.as_ref() else {
        return ("unknown", "?".into());
    };
    if ids.is_empty() {
        return ("low", "Empty".into());
    }
    let sum: Option<u32> = ids
        .iter()
        .map(|&id| score(people, id, stat).map(u32::from))
        .sum();
    let Some(sum) = sum else {
        return ("unknown", "?".into());
    };
    let avg = sum as f32 / ids.len() as f32;
    let tone = if avg >= 7.0 {
        "high"
    } else if avg >= 4.0 {
        "mid"
    } else {
        "base"
    };
    (tone, format!("{} · {avg:.1}", &stat[..1]))
}

fn roster_line(room: &Room, people: People, step: Transfer, remove: bool) -> impl IntoView + use<> {
    let mut ids = room.dwellers.clone().unwrap_or_default();
    let list = |ids: &[u32]| {
        if ids.is_empty() {
            return "Empty".to_string();
        }
        ids.iter()
            .map(|&id| name(people, id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let before = list(&ids);
    if remove {
        ids.retain(|&id| id != step.id)
    } else {
        ids.push(step.id)
    }
    let after = list(&ids);
    view! {<div><b>{format!("{} #{}",label(&room.kind),room.id)}</b><p>{before}" → "{after}</p></div>}
}

fn preview(plan: Planner, people: People, t: Transfer) -> impl IntoView {
    let title = format!("Transfer {} · #{}?", name(people, t.id), t.id);
    let lines = plan.draft.with(|d| {
        let rooms = &d.layout().rooms;
        (
            roster_line(&rooms[t.source], people, t, true),
            roster_line(&rooms[t.target], people, t, false),
        )
    });
    view! {
        <h3>{title}</h3>
        <div class="transfer-lines">{lines}</div>
        <p>"Preview only · Production timers and output are unchanged."</p>
        <button class="primary" on:click=move |_|plan.confirm_transfer(t)>"Confirm transfer"</button>
        <button on:click=move |_|plan.cancel()>"Cancel transfer"</button>
    }
}

fn candidates(data: &Layout, people: People, index: usize, plan: Planner) -> AnyView {
    let Some((room, (stat, capacity))) = data.rooms.get(index).and_then(|r| Some((r, r.job()?)))
    else {
        return view!{<p>"Select Power, Diner, Water, Medbay or Science lab to compare workers."</p>}.into_any();
    };
    let title = format!("{} #{} · Base {stat}", label(&room.kind), room.id);
    if let Err(reason) = data.receiving(index) {
        return view! {<h3>{title}</h3><p>{reason}</p>}.into_any();
    }
    let slots = capacity - room.dwellers.as_ref().map_or(0, Vec::len);
    let mut ranked = people.roster.with_value(|r| {
        r.keys()
            .filter_map(|&id| {
                let t = data.transfer(id, index).ok()?;
                let value = score(people, id, stat)?;
                Some((std::cmp::Reverse(value), id, t))
            })
            .collect::<Vec<_>>()
    });
    ranked.sort_by_key(|&(value, id, _)| (value, id));
    let empty = ranked.is_empty();
    let cards=ranked.into_iter().map(|(value,id,t)|{
        let from=&data.rooms[t.source];
        let source=format!("From {} #{}",label(&from.kind),from.id);
        let person=format!("{} · #{id}",name(people,id));
        view!{
            <button disabled=move||plan.source.get().is_some() on:click=move |_|plan.offer(id,index)>
                <strong>{person}</strong><span>{source}</span><b>{format!("{}/10",value.0)}</b>
            </button>
        }
    }).collect_view();
    view!{
        <h3>{title}</h3>
        <p>{format!("{slots} of {capacity} slots open · Ranked by base {stat}, excluding equipment. Choose a worker or drag an assigned name onto a room.")}</p>
        {empty.then_some(view!{<p>"No eligible transfers with a known score."</p>})}
        <div class="candidates">{cards}</div>
    }.into_any()
}

pub(super) fn panel(selection: Selection, people: People) -> impl IntoView {
    let plan = selection.plan;
    let node = NodeRef::<leptos::html::Section>::new();
    Effect::new(move |_| {
        if plan.transfer.get().is_some()
            && let Some(el) = node.get()
        {
            let _ = el.focus();
            el.scroll_into_view();
        }
    });
    let content = move || {
        if let Some(t) = plan.transfer.get() {
            return preview(plan, people, t).into_any();
        }
        selection
            .active
            .get()
            .map(|index| {
                plan.draft
                    .with_untracked(|d| candidates(d.layout(), people, index, plan))
            })
            .into_any()
    };
    view! {<section tabindex="-1" class="staff" aria-label="Staff assignments" node_ref=node hidden=move||selection.active.get().is_none()>
        <small>"STAFF ASSIGNMENTS"</small>
        {content}
    </section>}
}
