mod inventory;
mod roster;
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
}

async fn prepare(file: File) -> Result<Download, &'static str> {
    if file.size() == 0. || file.size() > MAX_BYTES as f64 {
        return Err("Choose a non-empty file up to 8 MiB.");
    }
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "Could not read this file.")?;
    let save = Save::open(&Uint8Array::new(&buffer).to_vec()).map_err(|e| match e {
        Error::Document => "The decoded file does not contain a supported vault.",
        Error::Verification => "Verification failed. Download blocked.",
        _ => "Could not decode this file. Choose an encrypted Fallout Shelter save.",
    })?;
    let result = save
        .export(None)
        .map_err(|_| "Verification failed. Download blocked.")?;
    let url = blob_url(&result.file)?;
    let name = file.name();
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    Ok(Download {
        save: Arc::new(save),
        edited_name: format!("{stem}-edited.sav"),
        url,
        name: format!("{stem}-copy.sav"),
        summary: format!(
            "{name} · {} sections · {} decoded bytes",
            result.sections, result.json_bytes
        ),
    })
}

fn blob_url(bytes: &[u8]) -> Result<String, &'static str> {
    let parts = Array::of1(&Uint8Array::from(bytes));
    let blob = Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Could not create a copy.")?;
    Url::create_object_url_with_blob(&blob).map_err(|_| "Download unavailable in this browser.")
}

#[component]
fn ResourceEditor(save: Arc<Save>, filename: String) -> impl IntoView {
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
    if initial.is_empty() && save.roster().is_empty() && save.inventory().is_empty() {
        return view!{<p>"No editable fields found. You can still download an unchanged copy."</p>}.into_any();
    }
    let original = StoredValue::new(initial.clone());
    let drafts = RwSignal::new(initial);
    let link = RwSignal::new(None::<String>);
    let error = RwSignal::new(false);
    let release = move || {
        if let Some(url) = link.get_untracked() {
            let _ = Url::revoke_object_url(&url);
        }
    };
    on_cleanup(release);
    let invalidate = move || {
        release();
        link.set(None);
        error.set(false);
    };
    let people = roster::People {
        roster: StoredValue::new(save.roster().clone()),
        drafts: RwSignal::new(Default::default()),
    };
    let stock = inventory::Stock::new(save.inventory());
    let inventory_panel = (!save.inventory().is_empty()).then(|| stock.panel(invalidate));
    let has_resources = !original.with_value(|v| v.is_empty());
    let residents = (!save.roster().is_empty()).then(|| roster::panel(people, invalidate));
    let changes = Memo::new(move |_| {
        let mut edits = Changes::new();
        for (kind, input) in drafts.get() {
            let value = kind.normalize(&input)?;
            if original.with_value(|values| values[&kind] != value) {
                edits.insert(kind, value);
            }
        }
        Some(edits)
    });
    let count = move || {
        if !people.valid() {
            return None;
        }
        let item_count = stock.edits()?.len();
        changes.with(|e| {
            e.as_ref()
                .map(|c| c.len() + item_count + people.drafts.with(|d| d.len()))
        })
    };
    let prepare_edit = move |_| {
        if let Some(edits) = changes.get().filter(|_| count().is_some_and(|n| n > 0)) {
            let Some(items) = stock.edits() else { return };
            match save
                .export_with_inventory(&edits, &people.drafts.get(), &items)
                .ok()
                .and_then(|copy| blob_url(&copy.file).ok())
            {
                Some(url) => link.set(Some(url)),
                None => error.set(true),
            }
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
                    view!{
                <div>
                    <label for=id>{label}</label>
                    <input id=id inputmode=if kind.fractional(){"decimal"}else{"numeric"}
                        autocomplete="off" aria-describedby=hint.clone()
                        aria-invalid=move ||valid().is_none().to_string()
                        prop:value=current on:input=move |ev|{
                            invalidate();
                            drafts.update(|d|{d.insert(kind,event_target_value(&ev));});
                        }/>
                    <div class="hint" id=hint role="status">{move ||match valid(){
                        None if kind.fractional()=>"0–999,999 · Up to 2 decimals".to_owned(),
                        None=>"Whole numbers only · 0–999,999".to_owned(),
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
        <div class="editor">
            <div hidden=!has_resources>{panels}
            <p class="note">"The editor accepts up to 999,999. Your vault’s storage limits may be lower."</p></div>
            {inventory_panel}
            {residents}
            <div class="review">
                <strong role="status">{move ||match count(){
                    None=>"Check highlighted values".to_owned(),
                    Some(0)=>"No changes".to_owned(),
                    Some(1)=>"1 change".to_owned(),
                    Some(v)=>format!("{v} changes"),
                }}</strong>
                <button on:click=move |_|{invalidate();stock.reset();people.drafts.set(Default::default());drafts.set(original.get_value());}>"Reset all"</button>
            </div>
            <button class="primary" on:click=prepare_edit
                disabled=move ||count().is_none_or(|n|n==0) ||link.get().is_some()>
                "Verify changes"
            </button>
            {move ||link.get().map(|url|view!{<a href=url download=filename.clone()>"Download edited copy ↓"</a>})}
            {move ||error.get().then(||view!{<p role="alert">"Export failed. Try another value."</p>})}
        </div>
    }.into_any()
}

#[component]
fn App() -> impl IntoView {
    let (download, set_download) = signal(None::<Download>);
    let (status, set_status) = signal(String::new());
    let (busy, set_busy) = signal(false);
    let clear = move || {
        if let Some(old) = download.get_untracked() {
            let _ = Url::revoke_object_url(&old.url);
        }
        set_download.set(None);
        set_status.set(String::new());
    };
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
                    set_status.set("Original verified".into());
                    set_download.set(Some(item));
                }
                Err(msg) => set_status.set(msg.into()),
            }
            set_busy.set(false);
        });
    };
    view! {
    <main>
    <header><strong>"VAULT EDITOR"</strong><small>"●  LOCAL ONLY"</small></header>
    <section class:loaded=move ||download.with(Option::is_some)>
    <div class="door" aria-hidden="true"><div></div></div>
    <small>"FALLOUT SHELTER  /  SAVE UTILITY"</small>
    <h1>{move ||if download.with(Option::is_some){"Vault editor"}else{"Edit your vault"}}</h1>
    <p>"Edit inventory, dwellers and resources and download a separate save. Your file stays on this device."</p>
    <div role="status">{status}</div>
    {move || match download.get(){
    Some(item)=>view!{<div class="summary">{item.summary}</div><ResourceEditor save=item.save filename=item.edited_name/><a class="original" href=item.url download=item.name>"Download unchanged copy ↓"</a><button on:click=move |_|clear()>"Close file"</button>}.into_any(),
    None=>view!{<label class="picker">"Open save file"<input type="file" accept=".sav" disabled=busy on:change=select/></label><footer>".sav files · Up to 8 MiB"</footer>}.into_any()
    }}
    </section>
    <aside>"Experimental · Keep a backup. Game compatibility is unverified."</aside>
    </main>
    }
}
fn main() {
    leptos::mount::mount_to_body(App);
}
