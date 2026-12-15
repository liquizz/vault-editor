use js_sys::{Array, Uint8Array};
use leptos::prelude::*;
use vault_core::{Error, MAX_BYTES, verified_copy};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, File, HtmlInputElement, Url};

#[derive(Clone)]
struct Download {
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
    let result = verified_copy(&Uint8Array::new(&buffer).to_vec()).map_err(|e| match e {
        Error::Document => "The decoded file does not contain a supported vault.",
        Error::Verification => "Verification failed. Download blocked.",
        _ => "Could not decode this file. Choose an encrypted Fallout Shelter save.",
    })?;
    let parts = Array::of1(&Uint8Array::from(result.file.as_slice()));
    let blob = Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Could not create a copy.")?;
    let url = Url::create_object_url_with_blob(&blob)
        .map_err(|_| "Download unavailable in this browser.")?;
    let name = file.name();
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    Ok(Download {
        url,
        name: format!("{stem}-copy.sav"),
        summary: format!(
            "{name} · {} sections · {} decoded bytes",
            result.sections, result.json_bytes
        ),
    })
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
                    set_status.set("Verified · Decoded contents match exactly.".into());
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
    <h1>"Check your save"</h1>
    <p>"Open a save to verify its contents and download an unchanged copy. Your file stays on this device."</p>
    <div role="status">{status}</div>
    {move || match download.get(){
    Some(item)=>view!{<div class="summary">{item.summary}</div><a href=item.url download=item.name>"Download copy ↓"</a><button on:click=move |_|clear()>"Close file"</button>}.into_any(),
    None=>view!{<label>"Open save file"<input type="file" accept=".sav" disabled=busy on:change=select/></label><footer>".sav files · Up to 8 MiB"</footer>}.into_any()
    }}
    </section>
    <aside>"Read-only preview · Keep a backup of your original save."</aside>
    </main>
    }
}
fn main() {
    leptos::mount::mount_to_body(App);
}
