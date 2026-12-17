use super::Planner;
use leptos::{prelude::*, task::spawn_local};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use vault_core::{LayoutAction, LayoutDraft, fingerprint};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/plans.js")]
extern "C" {
    #[wasm_bindgen(catch,js_name=localPlans)]
    async fn local_plans(
        expected: Option<String>,
        next: Option<String>,
    ) -> Result<JsValue, JsValue>;
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Record {
    version: u8,
    source: String,
    start: String,
    steps: Vec<LayoutAction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    room_ids: Vec<u32>,
}
fn builds(steps: &[LayoutAction]) -> usize {
    steps
        .iter()
        .filter(|s| matches!(s, LayoutAction::BuildStorage(_)))
        .count()
}
fn imported_ids(d: &LayoutDraft) -> Vec<u32> {
    d.layout()
        .rooms
        .iter()
        .filter(|r| !r.planned)
        .map(|r| r.id)
        .collect()
}
impl Record {
    fn compatible(&self, base: RwSignal<LayoutDraft>) -> bool {
        match self.version {
            1 => builds(&self.steps) == 0,
            2 => base.with(imported_ids) == self.room_ids,
            _ => false,
        }
    }
}
type Library = BTreeMap<String, Record>;
#[derive(Clone, Copy, PartialEq)]
enum Prompt {
    Apply,
    Discard,
    Overwrite,
    Delete,
}

#[derive(Clone, Copy)]
pub struct Book {
    pub active: RwSignal<bool>,
    pub before: RwSignal<bool>,
    branch: RwSignal<LayoutDraft>,
    base: RwSignal<LayoutDraft>,
    other: RwSignal<LayoutDraft>,
    variant: RwSignal<String>,
    funds: Memo<Option<u32>>,
    source: StoredValue<String>,
    key: Memo<Option<String>>,
    start: RwSignal<String>,
    name: RwSignal<String>,
    expanded: RwSignal<bool>,
    library: RwSignal<Library>,
    raw: RwSignal<Option<String>>,
    selected: RwSignal<String>,
    busy: RwSignal<bool>,
    prompt: RwSignal<Option<Prompt>>,
    message: RwSignal<String>,
    pub pan: StoredValue<Option<(i32, i32)>>,
}

pub(super) fn summary(steps: &[LayoutAction]) -> String {
    let (mut moves, mut upgrades, mut transfers, mut cost) = (0, 0, 0, 0u64);
    for step in steps {
        match step {
            LayoutAction::BuildStorage(_) => (),
            LayoutAction::Place(_) => moves += 1,
            LayoutAction::Upgrade(u) => {
                upgrades += 1;
                cost += u64::from(u.cost)
            }
            LayoutAction::Transfer(_) => transfers += 1,
        }
    }
    let count = |n: u32, label: &str| format!("{n} {label}{}", if n == 1 { "" } else { "s" });
    let caveat = if moves + transfers > 0 {
        " · Move and transfer costs unknown"
    } else {
        ""
    };
    let added = builds(steps);
    if added > 0 {
        return format!(
            "+{added} Storage · +{} columns · Construction cost unknown · {moves} moves · {transfers} transfers · {upgrades} upgrades (est. {cost} caps){caveat}",
            added * 3
        );
    }
    format!(
        "{} · {} · {} · Est. {cost} caps{caveat}",
        count(moves, "move"),
        count(upgrades, "upgrade"),
        count(transfers, "transfer")
    )
}

impl Planner {
    pub fn editor(mut self) -> Self {
        let b = self.book;
        if !b.active.get() {
            return self;
        }
        self.draft = if !b.before.get() {
            b.branch
        } else if b.variant.get().is_empty() {
            b.base
        } else {
            b.other
        };
        self.budget = b.funds;
        self.sandbox = true;
        self
    }
}
impl Book {
    pub fn new(
        live: RwSignal<LayoutDraft>,
        budget: Memo<Option<u32>>,
        source: String,
        inputs: Memo<Option<String>>,
    ) -> Self {
        let base = RwSignal::new(LayoutDraft::new(live.get_untracked().layout().clone()));
        let funds = Memo::new(move |_| live.with(|d| d.balance(budget.get()).ok()));
        let key = Memo::new(move |_| {
            let mut bytes = inputs.get()?.into_bytes();
            live.with(|d| serde_json::to_writer(&mut bytes, d.actions()))
                .ok()?;
            Some(fingerprint(&bytes))
        });
        Self {
            active: RwSignal::new(false),
            before: RwSignal::new(false),
            branch: RwSignal::new(base.get_untracked()),
            other: RwSignal::new(base.get_untracked()),
            variant: RwSignal::new(String::new()),
            base,
            funds,
            source: StoredValue::new(source),
            key,
            start: RwSignal::new(String::new()),
            name: RwSignal::new(String::new()),
            expanded: RwSignal::new(false),
            library: RwSignal::new(Library::new()),
            raw: RwSignal::new(None),
            selected: RwSignal::new(String::new()),
            busy: RwSignal::new(false),
            prompt: RwSignal::new(None),
            message: RwSignal::new(String::new()),
            pan: StoredValue::new(None),
        }
    }
    pub fn clear_prompt(self) {
        self.prompt.set(None);
        self.message.set(String::new())
    }
    fn say(self, s: &str) {
        self.message.set(s.to_owned())
    }
    fn conflict(self) -> bool {
        self.key.get().as_ref() != Some(&self.start.get())
    }
    fn record(self) -> Record {
        let steps = self.branch.with(|d| d.actions().to_vec());
        let structural = builds(&steps) > 0;
        Record {
            version: if structural { 2 } else { 1 },
            room_ids: if structural {
                self.base.with(imported_ids)
            } else {
                vec![]
            },
            source: self.source.get_value(),
            start: self.start.get(),
            steps,
        }
    }
    pub fn dirty(self) -> bool {
        if !self.active.get() {
            return false;
        }
        let current = self.record();
        !current.steps.is_empty()
            && self
                .library
                .with(|l| l.get(self.name.get().trim()) != Some(&current))
    }
    fn sync(self, next: Option<Library>) {
        if self.busy.get_untracked() {
            return;
        }
        let expected = self.raw.get_untracked();
        if next.is_some() && expected.is_none() {
            self.say("Load local plans before saving.");
            return;
        }
        let update = next.map(|data| serde_json::to_string(&data).unwrap());
        self.busy.set(true);
        spawn_local(async move {
            let result = local_plans(expected.clone(), update.clone()).await;
            if self.busy.is_disposed() {
                return;
            }
            self.busy.set(false);
            let Some(previous) = result.ok().and_then(|v| v.as_string()) else {
                self.say("Storage unavailable. Continue planning in memory or retry.");
                return;
            };
            let changed = update.is_some() && expected.as_ref() != Some(&previous);
            let raw = if changed {
                previous
            } else {
                update.unwrap_or(previous)
            };
            let Ok(entries) = serde_json::from_str::<Library>(&raw) else {
                self.say("Unreadable library. No plans replaced.");
                return;
            };
            if entries.values().any(|r| !matches!(r.version, 1 | 2)) {
                self.say("Unsupported blueprint version. Library left unchanged.");
                return;
            }
            self.raw.set(Some(raw));
            self.library.set(entries);
            self.say(if changed {
                "Library changed in another tab. Review before retrying."
            } else {
                "Local plans up to date."
            });
        });
    }
    fn load(self) {
        self.expanded.set(true);
        if self.raw.get_untracked().is_none() {
            self.sync(None)
        }
    }
    fn open(self, p: Planner, saved: Option<Record>) {
        self.expanded.set(true);
        if self.active.get_untracked() {
            return;
        }
        let Some(key) = self.key.get_untracked() else {
            self.say("Fix invalid edits before planning.");
            return;
        };
        let name = if saved.is_some() {
            self.selected.get_untracked()
        } else {
            String::new()
        };
        let steps = match saved {
            Some(r) if !r.compatible(p.draft) || r.source != self.source.get_value() => {
                self.say("Incompatible plan or different vault file.");
                return;
            }
            Some(r) if r.start != key => {
                self.say("Starting draft differs. Restore the original edits or start a new plan.");
                return;
            }
            Some(r) => r.steps,
            None => vec![],
        };
        let live = p.draft.get_untracked();
        let branch = match live.proposal(&steps, p.budget.get_untracked()) {
            Ok(d) => d,
            Err(msg) => {
                self.say(msg);
                return;
            }
        };
        p.cancel();
        self.clear_prompt();
        self.name.set(name);
        self.start.set(key);
        self.base.set(LayoutDraft::new(live.layout().clone()));
        self.branch.set(branch);
        self.before.set(false);
        self.variant.set(String::new());
        self.active.set(true);
        self.load();
    }
    fn close(self, p: Planner) {
        p.cancel();
        self.active.set(false);
        self.before.set(false);
        self.variant.set(String::new());
        self.clear_prompt();
        self.name.set(self.selected.get_untracked());
    }
    fn apply(self, p: Planner) {
        if self.conflict() {
            self.say("Draft changed. Restore it before applying.");
            return;
        }
        let steps = self.record().steps;
        let name = self.name.get_untracked();
        let title = if name.trim().is_empty() {
            "Untitled"
        } else {
            name.trim()
        };
        p.change(|d| d.apply_plan(title.to_owned(), &steps, p.budget.get_untracked()));
        if p.issue.get_untracked().is_none() {
            self.close(p)
        }
    }
    pub fn save_named(self, name: &str) {
        self.expanded.set(true);
        if !self.active.get_untracked() {
            self.say("Start a blueprint first.");
            return;
        }
        self.name.set(name.to_owned());
        self.write(false, false);
    }
    fn ready(self) -> bool {
        self.active.get_untracked()
            && !self.before.get_untracked()
            && !self.conflict()
            && self.branch.with_untracked(|d| !d.actions().is_empty())
    }
    fn write(self, rename: bool, confirmed: bool) {
        self.clear_prompt();
        let name = self.name.get_untracked().trim().to_owned();
        if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
            self.say("Use a name of 1–40 characters.");
            return;
        }
        let mut entries = self.library.get_untracked();
        if entries.contains_key(&name) && !confirmed {
            if rename {
                self.say("Name already in use.")
            } else {
                self.prompt.set(Some(Prompt::Overwrite))
            }
            return;
        }
        let record = if rename {
            let Some(r) = entries.remove(&self.selected.get_untracked()) else {
                return;
            };
            r
        } else {
            if !self.ready() {
                self.say("Add actions to a matching draft first.");
                return;
            }
            self.record()
        };
        entries.insert(name.clone(), record);
        self.selected.set(name);
        self.sync(Some(entries));
    }
    fn confirm(self, p: Planner) {
        let prompt = self.prompt.get_untracked();
        self.clear_prompt();
        match prompt {
            Some(Prompt::Apply) => self.apply(p),
            Some(Prompt::Discard) => self.close(p),
            Some(Prompt::Overwrite) => self.write(false, true),
            Some(Prompt::Delete) => {
                let mut entries = self.library.get_untracked();
                entries.remove(&self.selected.get_untracked());
                self.selected.set(String::new());
                self.sync(Some(entries));
            }
            None => (),
        }
    }
}

fn confirmation(p: Planner) -> impl IntoView {
    let b = p.book;
    move || {
        b.prompt.get().map(|question|{
        let text=match question{
            Prompt::Apply=>"Apply all steps to the layout preview?",
            Prompt::Discard=>"Discard unsaved blueprint changes?",
            Prompt::Overwrite=>"Overwrite the saved plan with this name?",
            Prompt::Delete=>"Delete this local plan permanently?",
        };
        view!{<div class="bp-row decision" role="alert">
            <strong>{text}</strong>
            <button disabled=move||b.busy.get() on:click=move |_|b.confirm(p)>"Yes, proceed"</button>
            <button on:click=move |_|b.clear_prompt()>"Go back"</button>
        </div>}
    })
    }
}

fn library(p: Planner) -> impl IntoView {
    let b = p.book;
    let missing = move || b.busy.get() || !b.library.with(|l| l.contains_key(&b.selected.get()));
    let options = move || {
        b.library.get().into_iter().map(|(name,r)|{
        let selected=name.clone();
        let other=r.source!=b.source.get_value();
        view!{<option selected=move||b.selected.get()==selected value=name.clone()>{name.clone()}{if other{" · Other file"}else{""}}</option>}
    }).collect_view()
    };
    let selected = move || {
        b.library
            .with(|l| l.get(&b.selected.get()).map(|r| summary(&r.steps)))
    };
    view! {
        <div class="bp-row" hidden=move||b.active.get()>
            <select aria-label="Local blueprint" on:change=move|ev|{
                b.clear_prompt();
                let name=event_target_value(&ev);
                b.selected.set(name.clone());b.name.set(name);
            }>
                <option value="" selected=move||b.selected.get().is_empty()>"Select a local plan"</option>
                {options}
            </select>
            <button disabled=missing on:click=move |_|b.open(p,b.library.with_untracked(|l|l.get(&b.selected.get_untracked()).cloned()))>"Open plan"</button>
            <button disabled=missing on:click=move |_|b.write(true,false)>"Rename"</button>
            <button disabled=missing on:click=move |_|b.prompt.set(Some(Prompt::Delete))>"Delete plan"</button>
            <span>{selected}</span>
        </div>
    }
}

fn alternatives(
    p: Planner,
    compare: impl Fn(bool) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let b = p.book;
    let matches = move || {
        b.library
            .get()
            .into_iter()
            .filter(|(_, r)| {
                r.compatible(b.base) && r.start == b.start.get() && r.source == b.source.get_value()
            })
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    };
    let choose = move |ev| {
        let name = event_target_value(&ev);
        if name.is_empty() {
            compare(false);
            return;
        }
        let Some(record) = b.library.with_untracked(|l| l.get(&name).cloned()) else {
            return;
        };
        let result = b
            .base
            .with_untracked(|d| d.proposal(&record.steps, b.funds.get_untracked()));
        match result {
            Ok(plan) => {
                compare(true);
                b.other.set(plan);
                b.variant.set(name)
            }
            Err(reason) => b.say(reason),
        }
    };
    view! {
        <select hidden=move||matches().is_empty() disabled=move||b.conflict() aria-label="Compare saved plan" prop:value=move||b.variant.get() on:change=choose>
            <option value="">"Compare saved…"</option>
            {move||matches().into_iter().map(|name|view!{<option value=name.clone()>{name.clone()}</option>}).collect_view()}
        </select>
    }
}

fn sandbox(p: Planner) -> impl IntoView {
    let b = p.book;
    let compare = move |before: bool| {
        if let Ok(Some(el)) = document().query_selector(".layout .viewport") {
            b.pan.set_value(Some((el.scroll_left(), el.scroll_top())));
        }
        p.cancel();
        b.clear_prompt();
        b.variant.set(String::new());
        b.before.set(before);
    };
    let totals = move || {
        let shown = p.editor().draft;
        shown.with(|d| {
            let remaining = d
                .balance(b.funds.get())
                .map_or_else(|e| e.to_owned(), |n| format!("{n} caps remaining"));
            let title = if !b.before.get() {
                "Proposal".to_string()
            } else if b.variant.get().is_empty() {
                "Starting layout".to_string()
            } else {
                b.variant.get()
            };
            if builds(d.actions()) > 0 {
                format!(
                    "{title} · {} · Blueprint only. Construction cannot be applied or exported.",
                    summary(d.actions())
                )
            } else {
                format!("{title} · {} · {remaining}", summary(d.actions()))
            }
        })
    };
    let blocked = move || {
        b.busy.get()
            || b.conflict()
            || b.branch.with(|d| {
                d.actions().is_empty() || (d.spent() > 0 && d.balance(b.funds.get()).is_err())
            })
    };
    view! {
        <div hidden=move||!b.active.get()>
            <div class="bp-row">
                <button aria-pressed=move||(b.before.get()&&b.variant.get().is_empty()).to_string() on:click=move |_|compare(true)>"Starting layout"</button>
                <button aria-pressed=move||(!b.before.get()).to_string() on:click=move |_|compare(false)>"Proposal"</button>
                {alternatives(p,compare)}
                <button disabled=move||blocked()||b.before.get()||b.raw.get().is_none() on:click=move |_|b.write(false,false)>"Save plan"</button>
                <button disabled=move||blocked()||b.before.get()||b.branch.with(|d|builds(d.actions())>0) on:click=move |_|b.prompt.set(Some(Prompt::Apply))>"Apply plan"</button>
                <button disabled=move||b.busy.get() on:click=move |_|if b.dirty(){b.prompt.set(Some(Prompt::Discard))}else{b.close(p)}>"Close plan"</button>
            </div>
            <p>{totals}</p>
            <p hidden=move||!b.conflict()>"Starting draft changed. Restore those edits or close and start a fresh comparison."</p>
        </div>
    }
}

pub(super) fn panel(p: Planner) -> impl IntoView {
    let b = p.book;
    let exit = window_event_listener(leptos::ev::beforeunload, move |ev| {
        if b.dirty() {
            ev.prevent_default()
        }
    });
    on_cleanup(move || exit.remove());
    view! {
        <section class="bp-tools" aria-label="Blueprints">
            <div class="bp-row">
                <small>{move||if b.active.get(){"BLUEPRINT / SANDBOX"}else{"BLUEPRINTS"}}</small>
                <button hidden=move||b.active.get() on:click=move |_|b.open(p,None)>"New blueprint"</button>
                <button hidden=move||b.active.get() aria-expanded=move||b.expanded.get().to_string() on:click=move |_|if b.expanded.get_untracked(){b.expanded.set(false)}else{b.load()}>"Local plans"</button>
                <input hidden=move||!b.expanded.get() aria-label="Blueprint name" maxlength=40 placeholder="Blueprint name" prop:value=move||b.name.get() on:input=move|ev|{b.clear_prompt();b.name.set(event_target_value(&ev))}/>
            </div>
            <div hidden=move||!b.expanded.get()>
                {library(p)}{sandbox(p)}{confirmation(p)}
                <p role="status">{move||if b.busy.get(){"Accessing local plans…".to_owned()}else{b.message.get()}}</p>
                <p>"Local to this browser. Clearing site data erases plans. Keep your original file."
                    <button disabled=move||b.busy.get() on:click=move |_|{b.clear_prompt();b.sync(None)}>"Reload library"</button>
                </p>
            </div>
        </section>
    }
}
