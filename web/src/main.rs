mod audio;
use audio::{Cue, play};
mod history;
mod inventory;
mod layout;
mod roster;
mod terminal;
use js_sys::{Array, Uint8Array};
use leptos::prelude::*;
use std::sync::Arc;
use vault_core::{Changes, Error, MAX_BYTES, Resource, Save};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, File, HtmlInputElement, Url};

#[derive(Clone)]
struct Download {
    save: Arc<Save>,
    edited_name: String,
    url: String,
    name: String,
    summary: String,
    bytes: Arc<[u8]>,
    revision: Option<u32>,
    demo: bool,
}

async fn prepare(file: File) -> Result<Download, &'static str> {
    if file.size() == 0. || file.size() > MAX_BYTES as f64 {
        return Err("Choose a non-empty file up to 8 MiB.");
    }
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "Could not read this file.")?;
    open_bytes(&Uint8Array::new(&buffer).to_vec(), file.name(), false)
}

fn open_bytes(bytes: &[u8], name: String, demo: bool) -> Result<Download, &'static str> {
    let save = Save::open(bytes).map_err(|e| match e {
        Error::Document => "The decoded file does not contain a supported vault.",
        Error::Verification => "Verification failed. Download blocked.",
        _ => "Could not decode this file. Choose an encrypted Fallout Shelter save.",
    })?;
    let result = save
        .export(None)
        .map_err(|_| "Verification failed. Download blocked.")?;
    let url = blob_url(&result.file)?;

    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    Ok(Download {
        save: Arc::new(save),
        edited_name: format!("{stem}-edited.sav"),
        url,
        name: format!("{stem}-copy.sav"),
        summary: name,
        bytes: result.file.into(),
        revision: None,
        demo,
    })
}

fn blob_url(bytes: &[u8]) -> Result<String, &'static str> {
    let parts = Array::of1(&Uint8Array::from(bytes));
    let blob = Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Could not create a copy.")?;
    Url::create_object_url_with_blob(&blob).map_err(|_| "Download unavailable in this browser.")
}

fn resource_changes(
    original: StoredValue<Changes>,
    drafts: RwSignal<Changes>,
) -> Memo<Option<Changes>> {
    Memo::new(move |_| {
        let mut edits = Changes::new();
        for (kind, input) in drafts.get() {
            let value = kind.normalize(&input)?;
            if original.with_value(|values| values[&kind] != value) {
                edits.insert(kind, value);
            }
        }
        Some(edits)
    })
}

fn insufficient(planner: Option<layout::Planner>) -> bool {
    planner.is_some_and(|p| p.spent() > 0 && p.balance().is_err())
}

fn display_amount(
    kind: Resource,
    drafts: RwSignal<Changes>,
    planner: Option<layout::Planner>,
) -> String {
    if kind == Resource::Caps
        && let Some(p) = planner.filter(|p| p.spent() > 0)
    {
        return p.balance().map_or_else(|_| "—".into(), |n| n.to_string());
    }
    drafts.with(|d| kind.normalize(&d[&kind]).unwrap_or_else(|| "—".into()))
}

fn change_count(
    people: roster::People,
    stock: inventory::Stock,
    changes: Memo<Option<Changes>>,
    planner: Option<layout::Planner>,
) -> Option<usize> {
    if !people.valid() || insufficient(planner) {
        return None;
    }
    let item_count = stock.edits()?.len();
    let layout_count = planner.map_or(0, layout::Planner::count);
    changes.with(|e| {
        e.as_ref()
            .map(|c| c.len() + item_count + layout_count + people.drafts.with(|d| d.len()))
    })
}

fn workspace_prompt(
    availability: [(&'static str, bool); 5],
    tab: RwSignal<&'static str>,
    tools: layout::Tools,
    planner: Option<layout::Planner>,
) -> impl IntoView {
    terminal::prompt(
        availability
            .into_iter()
            .filter_map(|(name, ok)| ok.then_some(name))
            .chain(
                layout::COMMANDS
                    .iter()
                    .copied()
                    .filter(|_| planner.is_some()),
            )
            .collect(),
        move |cmd| {
            if let Some((name, _)) = availability.iter().find(|(name, _)| *name == cmd) {
                tab.set(*name)
            } else {
                tab.set("Layout");
                if let Some(plan) = planner
                    && matches!(cmd, "undo" | "redo")
                {
                    plan.editor().history(cmd);
                } else if let (Some(plan), Some(name)) =
                    (planner, cmd.strip_prefix("blueprint save "))
                {
                    plan.book.save_named(name);
                } else {
                    tools.run(cmd);
                }
            }
        },
    )
}

type EditedCopy = (String, Arc<[u8]>);

fn verify_draft(
    save: &Save,
    edits: &Changes,
    people: &vault_core::DwellerChanges,
    items: &vault_core::InventoryChanges,
    planner: Option<layout::Planner>,
) -> Result<Option<EditedCopy>, Error> {
    if let Some(plan) = planner.filter(|plan| plan.count() > 0) {
        plan.draft
            .with(|d| save.verify_preview(edits, people, items, d.actions()))?;
        return Ok(None);
    }
    let file = save.export_with_inventory(edits, people, items)?.file;
    let url = blob_url(&file).map_err(|_| Error::Verification)?;
    Ok(Some((url, file.into())))
}

#[component]
fn Workspace(
    save: Arc<Save>,
    filename: String,
    demo: bool,
    history: history::Session,
    dirty: RwSignal<bool>,
) -> impl IntoView {
    use Resource::*;
    let groups = [
        (
            "Currency",
            &[
                (Caps, "caps", "Caps"),
                (Quantum, "quantum", "Nuka-Cola Quantum"),
            ][..],
        ),
        (
            "Utilities",
            &[
                (Food, "food", "Food"),
                (Water, "water", "Water"),
                (Power, "power", "Power"),
            ][..],
        ),
        (
            "Medical supplies",
            &[
                (Stimpaks, "stimpaks", "Stimpaks"),
                (RadAway, "radaway", "RadAway"),
            ][..],
        ),
    ];
    let initial: Changes = groups
        .iter()
        .flat_map(|(_, items)| items.iter())
        .filter_map(|&(kind, _, _)| save.value(kind).map(|v| (kind, v.to_owned())))
        .collect();
    let layout = save.layout();
    if layout.is_none()
        && initial.is_empty()
        && save.roster().is_empty()
        && save.inventory().is_empty()
    {
        return view!{<p>"No editable fields found. You can still download an unchanged copy."</p>}.into_any();
    }
    let original = StoredValue::new(initial.clone());
    let drafts = RwSignal::new(initial);
    let link = RwSignal::new(None::<EditedCopy>);
    let preview_ok = RwSignal::new(false);
    let error = RwSignal::new(false);
    let release = move || {
        if let Some((url, _)) = link.get_untracked() {
            let _ = Url::revoke_object_url(&url);
        }
    };
    on_cleanup(release);
    let saved = RwSignal::new(false);
    let invalidate = move || {
        preview_ok.set(false);
        saved.set(false);
        release();
        link.set(None);
        error.set(false);
    };
    let people = roster::People {
        roster: StoredValue::new(save.roster().clone()),
        selected: RwSignal::new(None),
        search: RwSignal::new(String::new()),
        drafts: RwSignal::new(Default::default()),
    };
    let stock = inventory::Stock::new(save.inventory());
    let inventory_panel = (!save.inventory().is_empty()).then(|| stock.panel(invalidate));
    let has_inventory = inventory_panel.is_some();
    let has_resources = !original.with_value(|v| v.is_empty());
    let residents = (!save.roster().is_empty()).then(|| roster::panel(people, invalidate));
    let tab = RwSignal::new("Overview");
    let tools = layout::Tools::new();
    let inputs = Memo::new(move |_| {
        if !people.valid() {
            return None;
        }
        let items = stock.edits()?;
        let values = format!("{:?}|{:?}|{:?}", drafts.get(), people.drafts.get(), items);
        Some(vault_core::fingerprint(values.as_bytes()))
    });
    let planner = layout
        .map(|data| layout::Planner::new(data, drafts, save.fingerprint(), inputs, invalidate));
    let map = planner.map(|plan| layout::panel(plan, people, tab, tools));
    let review = planner.map(|plan| plan.review(people));
    let population = save.roster().len();

    let availability = [
        ("Overview", true),
        ("Resources", has_resources),
        ("Dwellers", population > 0),
        ("Inventory", inventory_panel.is_some()),
        ("Layout", map.is_some()),
    ];
    let navigation=availability.into_iter().filter(|(_,visible)|*visible).map(|(name,_)|view!{
        <button aria-pressed=move||tab.get()==name on:click=move |_|{play(Cue::Select);tab.set(name)}>{name}</button>
    }).collect_view();
    let prompt = workspace_prompt(availability, tab, tools, planner);
    let inventory_review = stock.pending(invalidate);
    let residents_review = move || {
        people
            .drafts
            .get()
            .into_iter()
            .map(|((id, label), input)| {
                let person = people.roster.with_value(|r| r[&id].clone());
                let field = person.field(label).unwrap();
                let value = field
                    .normalize(&input)
                    .unwrap_or_else(|| "Invalid".to_owned());
                let title = format!("{} #{id} · {label}", person.name());
                let delta = format!("{} → {value} · Undo", field.value);
                view! {<button class="change" on:click=move |_|{
                    invalidate();people.drafts.update(|d|{d.remove(&(id,label));});
                }><strong>{title}</strong>{delta}</button>}
            })
            .collect_view()
    };
    let resource_review = move || {
        groups
            .into_iter()
            .flat_map(|(_, fields)| fields.iter())
            .filter_map(|&(kind, _, label)| {
                let old = original.with_value(|o| o.get(&kind).cloned())?;
                let new = drafts
                    .with(|d| kind.normalize(&d[&kind]))
                    .unwrap_or_else(|| "Invalid".into());
                if new == old {
                    return None;
                }
                let delta = format!("{old} → {new} · Undo");
                Some(view! {<button class="change" on:click=move |_|{
                    invalidate();drafts.update(|d|{d.insert(kind,old.clone());});
                }><strong>{label}</strong>{delta}</button>})
            })
            .collect_view()
    };
    let snapshot=groups.into_iter().flat_map(|(_,fields)|fields.iter()).filter(|(k,_,_)|save.value(*k).is_some()).map(|&(kind,id,label)|{
        view!{<button class="metric" on:click=move |_|{play(Cue::Select);tab.set("Resources")}>
            <span class=format!("glyph {id}") aria-hidden="true">{match kind {Caps=>"₵",Power=>"ϟ",Water=>"◒",Food=>"◉",Quantum=>"✦",Stimpaks=>"+",RadAway=>"✚"}}</span>
            <span>{label}</span><b>{move||display_amount(kind,drafts,planner)}</b>
        </button>}
    }).collect_view();
    let changes = resource_changes(original, drafts);
    let count = move || change_count(people, stock, changes, planner);
    Effect::new(move |_| {
        dirty.set((count() != Some(0) && !saved.get()) || planner.is_some_and(|p| p.book.dirty()))
    });
    let prepare_edit = move |_| {
        let Some(edits) = changes.get().filter(|_| count().is_some_and(|n| n > 0)) else {
            return;
        };
        let Some(items) = stock.edits() else { return };
        let result = verify_draft(&save, &edits, &people.drafts.get(), &items, planner);
        error.set(result.is_err());
        preview_ok.set(matches!(result, Ok(None)));
        match result {
            Ok(download) => {
                link.set(download);
                play(Cue::Verified)
            }
            Err(_) => play(Cue::Error),
        }
    };
    let panels = groups
        .into_iter()
        .map(|(title, items)| {
            let fields = items
                .iter()
                .map(|&(kind, id, label)| {
                    let Some(start) = original.with_value(|v| v.get(&kind).cloned()) else {
                        return view! {<div class="missing">{label}<span>"Unavailable"</span></div>}
                            .into_any();
                    };
                    let current = move || drafts.with(|values| values[&kind].clone());
                    let valid = move || kind.normalize(&current());
                    let hint = format!("{id}-hint");
                    let budget=move||kind==Caps && planner.is_some_and(|p|p.spent()>0);
                    view!{
                <div>
                    <label for=id>{move||if budget(){"Caps before upgrades"}else{label}}</label>
                    <input id=id inputmode=if kind.fractional(){"decimal"}else{"numeric"}
                        autocomplete="off" aria-describedby=hint.clone()
                        aria-invalid=move ||(valid().is_none() || (kind==Caps && insufficient(planner))).to_string()
                        prop:value=current on:input=move |ev|{
                            invalidate();
                            drafts.update(|d|{d.insert(kind,event_target_value(&ev));});
                        }/>
                    <div class="hint" id=hint role="status">{move ||match valid(){
                        None if kind.fractional()=>"0–999,999 · Up to 2 decimals".to_owned(),
                        None=>"Whole numbers only · 0–999,999".to_owned(),
                        Some(_) if budget()=>planner.map(layout::Planner::summary).unwrap_or_default(),
                        Some(n) if n==start=>String::new(),
                        Some(n) if kind==Caps=>format!("{start} → {n} caps"),
                        Some(n)=>format!("{start} → {n}"),
                    }}</div>
                </div>
            }.into_any()
                })
                .collect_view();
            view! {<fieldset><legend>{title}</legend><div class="grid">{fields}</div></fieldset>}
        })
        .collect_view();
    view!{
        {prompt}
        <nav aria-label="Vault sections">{navigation}</nav>
        <div class="workspace" class:expanded=move||tab.get()=="Layout">
        <section class="editor">
            <div hidden=move||tab.get()!="Overview">
                <div class="banner">
                    <small>"VAULT OVERVIEW"</small>
                    <h2>"Vault status"</h2>
                    <div class="totals">
                        <button disabled=population==0 on:click=move |_|{play(Cue::Select);tab.set("Dwellers")}><b>{if population==0{"—".into()}else{population.to_string()}}</b>"Dwellers"</button>
                        <button disabled=!has_inventory on:click=move |_|{play(Cue::Select);tab.set("Inventory")}><b>{move||stock.total().filter(|_|has_inventory).map(|n|n.to_string()).unwrap_or_else(||"—".into())}</b>"Stored items"</button>
                    </div>
                </div>
                <div hidden=!has_resources class="snapshot"><h3>"Resource balances"</h3>
                <div class="metrics">{snapshot}</div></div>
            </div>
            <div hidden=move||tab.get()!="Resources" class="sheet">{panels}
            <p class="note">"Values up to 999,999. Your vault’s storage limits may be lower."</p></div>
            <div hidden=move||tab.get()!="Inventory" class="sheet">{inventory_panel}</div>
            <div hidden=move||tab.get()!="Dwellers" class="sheet">{residents}</div>
            <div hidden=move||tab.get()!="Layout" class="sheet layout">{map}</div>
        </section>
        <aside class="review">
            <div class="review-head"><h3>"Review changes"</h3>
                <button disabled=move||count()==Some(0)||planner.is_some_and(|p|p.book.active.get()) on:click=move |_|{invalidate();if let Some(plan)=planner{plan.reset()}stock.reset();people.drafts.set(Default::default());drafts.set(original.get_value());}>"Reset all"</button>
            </div>
            <strong role="status">{move ||match count(){
                None=>"Fix invalid values".to_owned(),
                Some(0)=>"No changes".to_owned(),
                Some(1)=>"1 change".to_owned(),
                Some(v)=>format!("{v} changes"),
            }}</strong>
            <p hidden=move||count()!=Some(0)>"Edits from every section will appear here."</p>
            <div class="diffs">{resource_review}{residents_review}{inventory_review}{review}</div>
            <p role="status" hidden=move||!preview_ok.get()>"Preview verified in memory. In-game layout effects are unconfirmed."</p>
            <button class="primary" on:click=prepare_edit hidden=move||link.get().is_some()
                disabled=move ||count().is_none_or(|n|n==0)>"Verify changes"</button>
            {move ||link.get().map(|(url,bytes)| if demo{
                view!{<p role="status">"Demo changes verified. Open your own save to download a copy."</p>}.into_any()
            }else{view!{<a class="primary" href=url download=filename.clone() on:click=move |_|saved.set(true)>"Download edited copy ↓"</a>{history.button(filename.clone(),bytes,Some(saved))}}.into_any()})}
            {move ||error.get().then(||view!{<p role="alert">"Export failed. Try another value."</p>})}
        </aside>
        </div>
    }.into_any()
}

// Handle typing once for both the command line and dynamically mounted editor fields.
// File pickers and dropdowns have their own selection sounds.
fn input_sound(event: web_sys::Event) {
    if let Some(input) = event
        .target()
        .and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        && input.type_() != "file"
    {
        play(Cue::Key);
    }
}

#[component]
fn App() -> impl IntoView {
    let (download, set_download) = signal(None::<Download>);
    let (status, set_status) = signal(String::new());
    let (busy, set_busy) = signal(false);
    let dirty = RwSignal::new(false);
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let screen = NodeRef::<leptos::html::Div>::new();
    let clear = move || {
        dirty.set(false);
        if let Some(el) = screen.get_untracked() {
            el.set_scroll_top(0);
        }
        if let Some(old) = download.get_untracked() {
            let _ = Url::revoke_object_url(&old.url);
        }
        set_download.set(None);
        set_status.set(String::new());
    };
    let home = move |_| {
        if dirty.get_untracked() {
            play(Cue::Error);
            let _ = dialog.get_untracked().unwrap().show_modal();
        } else {
            play(Cue::Close);
            clear();
        }
    };
    let demo = move || match open_bytes(
        include_bytes!("../../core/tests/demo.b64"),
        "Demo vault".into(),
        true,
    ) {
        Ok(item) => {
            play(Cue::Ready);
            set_download.set(Some(item))
        }
        Err(msg) => {
            play(Cue::Error);
            set_status.set(msg.into())
        }
    };
    let file_input = NodeRef::<leptos::html::Input>::new();
    let crt = RwSignal::new(true);
    let sound = RwSignal::new(audio::enabled());
    let select = move |ev: web_sys::Event| {
        let input = ev.target().unwrap().unchecked_into::<HtmlInputElement>();
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        input.set_value("");
        clear();
        set_busy.set(true);
        set_status.set("Checking your save…".into());
        leptos::task::spawn_local(async move {
            match prepare(file).await {
                Ok(item) => {
                    play(Cue::Ready);
                    set_status.set("Original verified".into());
                    set_download.set(Some(item));
                }
                Err(msg) => {
                    play(Cue::Error);
                    set_status.set(msg.into())
                }
            }
            set_busy.set(false);
        });
    };
    view! {
        <div class="terminal" class:crt=move||crt.get()>
        <dialog node_ref=dialog class="discard" aria-labelledby="discard-title" aria-describedby="discard-detail">
            <div class="titlebar"><span>"Session warning"</span><span aria-hidden="true">"[ ! ]"</span></div>
            <div class="discard-body">
                <h2 id="discard-title">"Discard changes?"</h2>
                <p id="discard-detail">"Returning to the main screen will discard unsaved edits and blueprint changes. Your original file and saved history will stay intact."</p>
                <form method="dialog">
                    <button class="primary" autofocus>"Keep editing"</button>
                    <button on:click=move |_|{play(Cue::Close);clear()}>"Discard changes"</button>
                </form>
            </div>
        </dialog>
        <div class="screen" node_ref=screen>
        <header><div class="bar">
            <button class="brand" title="Return to main screen" disabled=busy on:click=home>
                <i aria-hidden="true">">_"</i>"Vault Editor"
            </button>
            <small>"Local only"</small>
            <button class="sound-toggle" aria-label="Terminal sounds" aria-pressed=move||sound.get().to_string()
                on:click=move |_|sound.set(audio::toggle())>{move||if sound.get(){"[ SOUND ON ]"}else{"[ SOUND OFF ]"}}</button>
            <button class="crt-toggle" aria-label="CRT effects" aria-pressed=move||crt.get().to_string()
                on:click=move |_|crt.update(|v| *v = !*v)>{move||if crt.get(){"[ CRT ON ]"}else{"[ CRT OFF ]"}}</button>
        </div></header>
        <main on:input=input_sound>
        {move ||match download.get(){
            Some(item)=>{let history=history::Session::new(item.revision); view!{
                <div class="file">
                    <div><small>{if item.demo{"DEMO · SAMPLE DATA"}else{"VERIFIED SAVE"}}</small><h1>{item.summary.clone()}</h1></div>
                    <button on:click=home>"Close file"</button>
                </div>
                <Workspace save=item.save filename=item.edited_name demo=item.demo history=history dirty=dirty/>
                {(!item.demo).then(||view!{<a class="original" href=item.url download=item.name>"Download unchanged copy ↓"</a>{history.button(item.summary,item.bytes,None)}})}
            }.into_any()},
            None=>view!{
                <section class="landing">
                    <div class="titlebar"><span>"VAULT ACCESS TERMINAL"</span><span aria-hidden="true">"SYS. 07"</span></div>
                    <div class="intro">
                        <small>"Fallout Shelter // Save utility"</small>
                        <h1>"Vault Editor"<span class="cursor" aria-hidden="true"></span></h1>
                        <p>"Edit resources, dwellers and inventory. Verify your changes and save a separate copy."</p>
                        <div class="actions">
                            <label class="picker primary">"Open save file"<input node_ref=file_input type="file" on:click=move |_|play(Cue::Select) accept=".sav" disabled=busy on:change=select/></label>
                            <button on:click=move |_|demo() disabled=busy>"Try demo"</button>
                        </div>
                        <div class="hint">".sav files · Up to 8 MiB"</div>
                        <div role="status">{status}</div>
                    </div>
                    <img alt="" src="vault.svg"/>
                    <div class="console">
                        {terminal::prompt(vec!["open","demo"],move|cmd|{
                            if busy.get_untracked(){return}
                            match cmd{
                                "demo"=>demo(),
                                "open"=>if let Some(input)=file_input.get(){input.click()},
                                _=>{}
                            }
                        })}
                    </div>
                </section>
                <history::History busy=busy set_busy=set_busy set_download=set_download/>
            }.into_any()
        }}
        </main>
        </div>
        <footer><span>"Your save stays on this device."</span><span>"Experimental · Keep a backup before playing."</span></footer>
        </div>
    }
}
fn main() {
    leptos::mount::mount_to_body(App);
}
