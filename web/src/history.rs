use super::{Cue, Download, open_bytes, play};
use js_sys::{Array, Date, Uint8Array};
use leptos::{prelude::*, task::spawn_local};
use std::sync::Arc;
use wasm_bindgen::prelude::*;
use web_sys::Url;

#[wasm_bindgen(module = "/src/history.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn store(
        name: String,
        parent: Option<u32>,
        bytes: Uint8Array,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn list() -> Result<Array, JsValue>;
    #[wasm_bindgen(catch)]
    async fn read(id: u32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn remove(id: u32) -> Result<(), JsValue>;

    type Record;
    #[wasm_bindgen(method, getter)]
    fn id(this: &Record) -> u32;
    #[wasm_bindgen(method, getter)]
    fn parent(this: &Record) -> Option<u32>;
    #[wasm_bindgen(method, getter)]
    fn timestamp(this: &Record) -> f64;
    #[wasm_bindgen(method, getter)]
    fn name(this: &Record) -> String;
}

const NOTICE: &str = "Encrypted copies and filenames stay in this browser on this site. Anyone using this profile can open them. Clearing site data removes history. Keep a separate backup.";

#[derive(Clone, Copy)]
pub struct Session {
    parent: RwSignal<Option<u32>>,
    writing: RwSignal<bool>,
}

impl Session {
    pub fn new(parent: Option<u32>) -> Self {
        Self {
            parent: RwSignal::new(parent),
            writing: RwSignal::new(false),
        }
    }

    pub fn button(
        self,
        name: String,
        bytes: Arc<[u8]>,
        edited: Option<RwSignal<bool>>,
    ) -> impl IntoView {
        let saved = if edited.is_none() {
            self.parent
        } else {
            RwSignal::new(None)
        };
        let message = RwSignal::new("");
        let save = move |_| {
            let bytes = Uint8Array::from(bytes.as_ref());
            let name = name.clone();
            let parent = self.parent.get_untracked();
            self.writing.set(true);
            message.set("Saving…");
            spawn_local(async move {
                match store(name, parent, bytes).await {
                    Ok(id) => {
                        play(Cue::Verified);
                        // A newer draft may have replaced this verified copy while writing.
                        if saved.try_set(id.as_f64().map(|n| n as u32)).is_none()
                            && let Some(flag) = edited
                        {
                            flag.try_set(true);
                        }
                        message.try_set("");
                    }
                    Err(_) => {
                        play(Cue::Error);
                        message.try_set("Could not save. Storage may be full or blocked. Download a copy instead.");
                    }
                }
                self.writing.try_set(false);
            });
        };
        view! {
            <div class="archive">
                <button hidden=move||saved.get().is_some() disabled=move||self.writing.get() on:click=save>
                    {if edited.is_none() {"Save original to history"} else {"Save edit to history"}}
                </button>
                <div role="status">{move||saved.get().map_or_else(||message.get().to_owned(),|id|format!("Local revision #{id} · View history after closing"))}</div>
                <p class="note" hidden=move||saved.get().is_some()>{NOTICE}</p>
            </div>
        }
    }
}

#[derive(Clone)]
struct Revision {
    id: u32,
    name: String,
    detail: String,
}

async fn revisions() -> Result<Vec<Revision>, JsValue> {
    Ok(list()
        .await?
        .iter()
        .rev()
        .map(|value| {
            let row: Record = value.unchecked_into();
            let date =
                Date::new(&row.timestamp().into()).to_locale_string("en-GB", &JsValue::UNDEFINED);
            let source = row
                .parent()
                .map_or(String::new(), |id| format!(" · From #{id}"));
            Revision {
                id: row.id(),
                name: row.name(),
                detail: format!("{date}{source}"),
            }
        })
        .collect())
}

async fn load(id: u32, name: String) -> Result<Download, &'static str> {
    let bytes = read(id)
        .await
        .ok()
        .and_then(|v| v.dyn_into::<Uint8Array>().ok())
        .filter(|v| v.length() as usize <= vault_core::MAX_BYTES)
        .ok_or("Revision unavailable. Refresh history and try again.")?;
    let mut item = open_bytes(&bytes.to_vec(), name, false)?;
    item.revision = Some(id);
    Ok(item)
}

fn refresh(
    rows: RwSignal<Vec<Revision>>,
    message: RwSignal<&'static str>,
    set_busy: WriteSignal<bool>,
) {
    set_busy.set(true);
    message.set("Reading history…");
    spawn_local(async move {
        match revisions().await {
            Ok(items) => {
                message.set(if items.is_empty() {
                    "No saved revisions."
                } else {
                    ""
                });
                rows.set(items);
            }
            Err(_) => message.set("History unavailable. You can still open and download files."),
        }
        set_busy.set(false);
    });
}

fn delete_revision(
    id: u32,
    rows: RwSignal<Vec<Revision>>,
    message: RwSignal<&'static str>,
    set_busy: WriteSignal<bool>,
) {
    set_busy.set(true);
    spawn_local(async move {
        if remove(id).await.is_ok() {
            rows.update(|items| items.retain(|r| r.id != id));
            message.set("Revision deleted.");
        } else {
            message.set("Could not delete this revision. Try again.");
        }
        set_busy.set(false);
    });
}

#[component]
pub fn History(
    busy: ReadSignal<bool>,
    set_busy: WriteSignal<bool>,
    set_download: WriteSignal<Option<Download>>,
) -> impl IntoView {
    let visible = RwSignal::new(false);
    let rows = RwSignal::new(Vec::<Revision>::new());
    let message = RwSignal::new("");
    let export = RwSignal::new(None::<(u32, String, String)>);
    let release = move || {
        if let Some((_, url, _)) = export.get_untracked() {
            let _ = Url::revoke_object_url(&url);
        }
    };
    on_cleanup(release);
    let clear = move || {
        release();
        export.set(None);
        message.set("");
    };
    let toggle = move |_| {
        play(Cue::Select);
        clear();
        visible.update(|v| *v = !*v);
        rows.set(vec![]);
        if !visible.get_untracked() {
            return;
        }
        refresh(rows, message, set_busy);
    };
    let entry = move |row: Revision| {
        let id = row.id;
        let name = row.name.clone();
        let open = move |download_only: bool| {
            clear();
            set_busy.set(true);
            let name = name.clone();
            spawn_local(async move {
                match load(id, name).await {
                    Ok(item) if download_only => export.set(Some((id, item.url, item.name))),
                    Ok(item) => {
                        play(Cue::Ready);
                        set_download.set(Some(item));
                    }
                    Err(error) => message.set(error),
                }
                set_busy.set(false);
            });
        };
        let prepare = open.clone();
        let delete = move |_| {
            let prompt = format!(
                "Delete revision #{id} from this browser? This cannot be undone. Other revisions will stay."
            );
            if !window().confirm_with_message(&prompt).unwrap_or(false) {
                return;
            }
            clear();
            delete_revision(id, rows, message, set_busy);
        };
        view! {
            <li>
                <div><strong>{format!("#{id} · {}",row.name)}</strong><small>{row.detail}</small></div>
                <div class="revision-actions">
                    <button disabled=busy on:click=move |_|open(false)>"Reopen"</button>
                    <button disabled=busy on:click=move |_|prepare(true)>"Export"</button>
                    <button disabled=busy on:click=delete>"Delete"</button>
                </div>
                {move||export.get().filter(|(selected,_,_)|*selected==id).map(|(_,url,name)|view!{<a class="primary" href=url download=name.clone()>{format!("Download {name} ↓")}</a>})}
            </li>
        }
    };
    view! {
        <section class="history">
            <button disabled=busy aria-expanded=move||visible.get().to_string() on:click=toggle>
                {move||if visible.get(){"[ − ] Local history"}else{"[ + ] Local history"}}
            </button>
            <div hidden=move||!visible.get()>
                <p class="note">{NOTICE}</p>
                <div role="status">{message}</div>
                <ol>{move||rows.get().into_iter().map(entry).collect_view()}</ol>
            </div>
        </section>
    }
}
