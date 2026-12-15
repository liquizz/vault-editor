use js_sys::{Array, Uint8Array};
use leptos::prelude::*;
use std::sync::Arc;
use vault_core::{Error, MAX_BYTES, MAX_CAPS, Save};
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
fn CapsEditor(save: Arc<Save>, filename: String) -> impl IntoView {
    let Some(original) = save.caps() else {
        return view! {<p>"Caps unavailable for this save. You can still download an unchanged copy."</p>}.into_any();
    };
    let (text, set_text) = signal(original.to_string());
    let (link, set_link) = signal(None::<String>);
    let (error, set_error) = signal(false);
    let release = move || {
        if let Some(url) = link.get_untracked() {
            let _ = Url::revoke_object_url(&url);
        }
    };
    on_cleanup(release);
    let update = move |value| {
        release();
        set_link.set(None);
        set_error.set(false);
        set_text.set(value);
    };
    let value = move || {
        let input = text.get();
        if !input.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        input.parse::<u32>().ok().filter(|n| *n <= MAX_CAPS)
    };
    let prepare_edit = move |_| {
        if let Some(n) = value().filter(|n| *n != original) {
            match save
                .export(Some(n))
                .ok()
                .and_then(|copy| blob_url(&copy.file).ok())
            {
                Some(url) => set_link.set(Some(url)),
                None => set_error.set(true),
            }
        }
    };
    view! {
        <div class="editor">
            <label for="caps">"Caps"</label>
            <input id="caps" inputmode="numeric" autocomplete="off" aria-describedby="preview"
                prop:value=move || text.get() on:input=move |ev| update(event_target_value(&ev))/>
            <div id="preview" role="status">{move || match value() {
                None => "Enter a whole number from 0 to 999,999.".to_owned(),
                Some(n) if n == original => format!("Current balance: {original} caps"),
                Some(n) => format!("{original} → {n} caps"),
            }}</div>
            <button on:click=move |_| update(original.to_string())>"Reset"</button>
            <button class="primary" on:click=prepare_edit
                disabled=move || value().is_none_or(|n| n == original) || link.get().is_some()>
                "Verify changes"
            </button>
            {move || link.get().map(|url| view! {
                <a href=url download=filename.clone()>"Download edited copy ↓"</a>
            })}
            {move || error.get().then(|| view! {<p role="alert">"Export failed. Try another value."</p>})}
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
    <section>
    <div class="door" aria-hidden="true"><div></div></div>
    <small>"FALLOUT SHELTER  /  SAVE UTILITY"</small>
    <h1>"Edit your vault"</h1>
    <p>"Adjust caps and download a separate save. Your file stays on this device."</p>
    <div role="status">{status}</div>
    {move || match download.get(){
    Some(item)=>view!{<div class="summary">{item.summary}</div><CapsEditor save=item.save filename=item.edited_name/><a class="original" href=item.url download=item.name>"Download unchanged copy ↓"</a><button on:click=move |_|clear()>"Close file"</button>}.into_any(),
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
