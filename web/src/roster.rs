use leptos::prelude::*;
use vault_core::{Attribute, DwellerChanges, Roster};

#[derive(Clone, Copy)]
pub struct People {
    pub roster: StoredValue<Roster>,
    pub drafts: RwSignal<DwellerChanges>,
}
impl People {
    pub fn valid(self) -> bool {
        self.drafts.with(|drafts| {
            self.roster.with_value(|r| {
                drafts.iter().all(|(&(id, label), v)| {
                    r[&id].field(label).and_then(|f| f.normalize(v)).is_some()
                })
            })
        })
    }
}

fn input(
    field: Attribute,
    id: u32,
    people: People,
    invalidate: impl Fn() + Copy + Send + 'static,
) -> impl IntoView {
    let key = (id, field.label);
    let name = format!("person-{id}-{}", field.label.replace(' ', "-"));
    let hint = format!("{name}-hint");
    let mode = if field.is_text() {
        "text"
    } else if matches!(field.label, "Health" | "Happiness") {
        "decimal"
    } else {
        "numeric"
    };
    let label = field.label;
    let field = StoredValue::new(field);
    let current = move || {
        people
            .drafts
            .with(|d| d.get(&key).cloned())
            .unwrap_or_else(|| field.with_value(|f| f.value.clone()))
    };
    let invalid = move || field.with_value(|f| f.normalize(&current()).is_none());
    view! {
        <div>
        <label for=name.clone()>{label}</label>
        <input id=name autocomplete="off" inputmode=mode prop:value=current
            aria-invalid=move||invalid().to_string() aria-describedby=hint.clone()
            on:input=move|ev|{
                invalidate();
                let text=event_target_value(&ev);
                people.drafts.update(|d|{
                    if field.with_value(|f|f.normalize(&text).as_ref()==Some(&f.value)){
                        d.remove(&key);
                    }else{d.insert(key,text);}
                });
            }/>
        <div class="hint" id=hint>{move||field.with_value(|f|f.hint.clone())}</div>
        </div>
    }
}

pub fn panel(people: People, invalidate: impl Fn() + Copy + Send + 'static) -> impl IntoView {
    let search = RwSignal::new(String::new());
    let selected = RwSignal::new(None::<u32>);
    let roster = people.roster;
    let results = move || {
        let term = search.get().trim().to_lowercase();
        let matches =
            roster.with_value(|r| {
                r.values().filter_map(|person|{
            let id=person.id;
            let name=format!("{} · #{id}",person.name());
            if !name.to_lowercase().contains(&term){return None}
            Some(view!{
                <button aria-pressed=move|| (selected.get()==Some(id)).to_string()
                    on:click=move |_| selected.set(Some(id))>
                    {name}
                    {move||people.drafts.with(|d|d.keys().any(|k|k.0==id)).then_some(" •")}
                </button>
            })
        }).collect::<Vec<_>>()
            });
        if matches.is_empty() {
            view! {<p>"No dwellers match this search."</p>}.into_any()
        } else {
            matches.into_view().into_any()
        }
    };
    let detail = move || {
        selected.get().map(|id|{
        let person=roster.with_value(|r|r[&id].clone());
        let title=format!("{} · #{id}",person.name());
        let no_health=person.field("Health").is_none();
        let fields=person.fields.into_iter().map(|f|input(f,id,people,invalidate)).collect_view();
        view!{
            <h2>{title}</h2>
            <div class="grid">{fields}</div>
            {no_health.then_some(view!{<p class="note">"Health unavailable for this dweller."</p>})}
            <p class="note">"Level changes leave XP and maximum health unchanged. SPECIAL values exclude equipment bonuses."</p>
            <button on:click=move |_|{
                invalidate();
                people.drafts.update(|d|d.retain(|k,_|k.0!=id));
            }>"Reset this dweller"</button>
        }
    })
    };
    let preview = move || {
        people
            .drafts
            .get()
            .into_iter()
            .map(|((id, label), value)| {
                let field = roster.with_value(|r| r[&id].field(label).unwrap().clone());
                let after = field
                    .normalize(&value)
                    .unwrap_or_else(|| "Invalid value".into());
                view! {<button class="change" on:click=move |_|{
                    selected.set(Some(id));search.set(String::new());
                }>{format!("#{id} {label} · {} → {after}",field.value)}</button>}
            })
            .collect_view()
    };
    view! {
        <fieldset class="roster">
        <legend>{format!("Dwellers · {}",roster.with_value(|r|r.len()))}</legend>
        <input type="search" aria-label="Search dwellers" placeholder="Search by name or ID"
            prop:value=move ||search.get() on:input=move |ev|search.set(event_target_value(&ev))/>
        <div class="matches">{results}</div>
        {detail}
        <div class="pending">{preview}</div>
        </fieldset>
    }
}
