use super::{Cue, Selection, label, play};
use leptos::prelude::*;
use vault_core::{
    Changes, Layout, LayoutAction, LayoutDraft, Placement, Position, Resource, Transfer, Upgrade,
};

#[derive(Clone, Copy)]
pub struct Planner {
    pub book: super::plans::Book,
    pub sandbox: bool,
    pub draft: RwSignal<LayoutDraft>,
    pub index: RwSignal<usize>,
    pub list: RwSignal<bool>,
    pub scale: RwSignal<usize>,
    pub source: RwSignal<Option<usize>>,
    options: StoredValue<Vec<Placement>>,
    pub pending: RwSignal<Option<Placement>>,
    pub(super) budget: Memo<Option<u32>>,
    pub upgrading: RwSignal<Option<Upgrade>>,
    pub transfer: RwSignal<Option<Transfer>>,
    pub dragging: RwSignal<Option<u32>>,
    pub(super) issue: RwSignal<Option<&'static str>>,
    invalidate: Callback<()>,
}

fn position((row, col): Position) -> String {
    format!("F{row:02} C{col:02}")
}
fn describe(data: &Layout, step: Placement) -> String {
    let name = |i: usize| label(&data.rooms[i].kind);
    let operation = step.swap.map_or_else(
        || format!("Move {}", name(step.source)),
        |i| format!("Swap {} ↔ {}", name(step.source), name(i)),
    );
    format!(
        "{operation} · {} → {}",
        position(step.from),
        position(step.to)
    )
}

impl Planner {
    pub fn new(
        layout: Layout,
        drafts: RwSignal<Changes>,
        source: String,
        inputs: Memo<Option<String>>,
        invalidate: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let budget = Memo::new(move |_| {
            drafts.with(|d| {
                Resource::Caps
                    .normalize(d.get(&Resource::Caps)?)?
                    .parse()
                    .ok()
            })
        });
        let draft = RwSignal::new(LayoutDraft::new(layout.clone()));
        Self {
            book: super::plans::Book::new(draft, budget, source, inputs),
            sandbox: false,
            budget,
            draft,
            upgrading: RwSignal::new(None),
            transfer: RwSignal::new(None),
            dragging: RwSignal::new(None),
            list: RwSignal::new(layout.overlap),
            scale: RwSignal::new(1),

            index: RwSignal::new(0),
            source: RwSignal::new(None),
            options: StoredValue::new(Vec::new()),
            pending: RwSignal::new(None),
            issue: RwSignal::new(None),
            invalidate: Callback::new(move |()| invalidate()),
        }
    }
    pub fn count(self) -> usize {
        self.draft.with(|d| d.groups().count())
    }
    pub fn cancel(self) {
        self.transfer.set(None);
        self.dragging.set(None);
        self.upgrading.set(None);
        self.source.set(None);
        self.pending.set(None);
        self.issue.set(None);
    }
    pub(super) fn change(self, f: impl FnOnce(&mut LayoutDraft) -> Result<(), &'static str>) {
        if self.sandbox && self.book.before.get_untracked() {
            return;
        }
        let mut next = self.draft.get_untracked();
        if let Err(message) = f(&mut next) {
            self.issue.set(Some(message));
            play(Cue::Error);
            return;
        }
        self.cancel();
        if !self.sandbox {
            self.invalidate.run(());
        } else {
            self.book.clear_prompt();
        }
        self.draft.set(next);
        play(Cue::Confirm);
    }
    pub fn offer(self, id: u32, target: usize) {
        self.cancel();
        match self
            .draft
            .with_untracked(|d| d.layout().transfer(id, target))
        {
            Ok(step) => {
                self.transfer.set(Some(step));
                play(Cue::Select)
            }
            Err(reason) => {
                self.issue.set(Some(reason));
                play(Cue::Error)
            }
        }
    }
    pub fn confirm_transfer(self, t: Transfer) {
        self.change(|d| d.assign(t));
        if self.issue.get_untracked().is_none() {
            self.index.set(t.target)
        }
    }
    pub fn reset(self) {
        self.cancel();
        self.draft.update(LayoutDraft::reset);
    }
    pub fn history(self, cmd: &str) {
        if cmd == "undo" {
            self.change(LayoutDraft::undo)
        } else {
            self.change(|d| d.redo(self.budget.get_untracked()))
        }
    }
    pub fn start(self, i: usize) {
        self.cancel();
        self.options
            .set_value(self.draft.with_untracked(|d| d.destinations(i)));
        self.index.set(i);
        self.source.set(Some(i));
        play(Cue::Select);
    }
    pub fn propose(self, to: Position) {
        let Some(i) = self.source.get_untracked() else {
            return;
        };
        let result = self.draft.with_untracked(|d| d.preview(i, to));
        self.pending.set(result.ok());
        self.issue.set(result.err());
        play(if result.is_ok() {
            Cue::Select
        } else {
            Cue::Error
        });
    }
    // A click on blank grid space uses its column as the left edge.
    // Room buttons and highlighted targets handle their own precise positions.
    pub fn blank(self, event: &web_sys::MouseEvent) {
        use wasm_bindgen::JsCast;
        if self.source.get_untracked().is_none()
            || self.list.get_untracked()
            || event.target() != event.current_target()
        {
            return;
        }
        let Some(grid) = event
            .current_target()
            .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Ok(Some(header)) = grid.query_selector(".floor-no") else {
            return;
        };
        let label = header.get_bounding_client_rect();
        let width = grid.get_bounding_client_rect().width() - label.width();
        let x = f64::from(event.offset_x()) - label.width();
        if x < 0. || width <= 0. || label.height() <= 0. {
            return;
        }
        let cols = self.draft.with_untracked(|d| d.layout().columns);
        self.propose((
            (f64::from(event.offset_y()) / label.height()) as u16,
            (x * f64::from(cols) / width) as u16,
        ));
    }
    pub fn spent(self) -> u32 {
        self.draft.with(LayoutDraft::spent)
    }
    pub fn balance(self) -> Result<u32, &'static str> {
        self.draft.with(|d| d.balance(self.budget.get()))
    }
    pub fn summary(self) -> String {
        let cost = self.spent();
        if cost == 0 {
            return String::new();
        }
        match self.balance() {
            Ok(n) => format!("Upgrades −{cost} · {n} caps remaining"),
            Err(_) => {
                format!("Upgrades require {cost} caps. Increase the budget or undo an upgrade.")
            }
        }
    }
    pub fn review(self, people: super::People) -> impl IntoView {
        let actions = move || {
            self.draft.with(|d| {
                d.groups()
                    .map(|(name, steps)| {
                        if let Some(name) = name {
                            return format!(
                                "Blueprint · {name} · {}",
                                super::plans::summary(steps)
                            );
                        }
                        match steps[0] {
                            LayoutAction::Transfer(t) => format!(
                                "{} #{} · {} #{} → {} #{}",
                                super::staff::name(people, t.id),
                                t.id,
                                label(&d.layout().rooms[t.source].kind),
                                d.layout().rooms[t.source].id,
                                label(&d.layout().rooms[t.target].kind),
                                d.layout().rooms[t.target].id
                            ),
                            LayoutAction::Place(p) => describe(d.layout(), p),
                            LayoutAction::Upgrade(u) => format!(
                                "Upgrade {} #{} · L{} → L{} · −{} caps",
                                label(&d.layout().rooms[u.index].kind),
                                u.id,
                                u.from,
                                u.from + 1,
                                u.cost
                            ),
                        }
                    })
                    .collect::<Vec<_>>()
            })
        };
        let rows = move || {
            actions().into_iter().enumerate().map(|(i,text)|{
            view!{<button class="change" on:click=move |_|self.change(|draft|draft.remove(i))>
                <strong>"Layout preview"</strong>{text}" · Undo"</button>}
        }).collect_view()
        };
        view! {
            {rows}
            <p class="upgrade-total" hidden=move||self.spent()==0>{move||self.summary()}</p>
            <p hidden=move||self.count()==0>"Layout changes are preview only. Reset layout to download other edits."</p>
            <p role="alert" hidden=move||self.issue.get().is_none()>{move||self.issue.get()}</p>
        }
    }
}

fn destinations(plan: Planner) -> impl IntoView {
    let choices = plan.options.get_value();
    let options = choices
        .iter()
        .enumerate()
        .map(|(n, &step)| {
            let text = plan.draft.with_untracked(|d| describe(d.layout(), step));
            view! {<option value=n.to_string()>{text}</option>}
        })
        .collect_view();
    let choices = StoredValue::new(choices);
    let selected = move || {
        plan.pending
            .get()
            .and_then(|p| choices.with_value(|c| c.iter().position(|v| *v == p)))
            .map(|n| n.to_string())
            .unwrap_or_default()
    };
    let hint = if choices.with_value(|opts| opts.is_empty()) {
        "No safe destinations found"
    } else {
        "Choose a highlighted destination"
    };
    view! {
        <div class="destinations">
            <select aria-label="Move or swap destination" prop:value=selected
                on:change=move|ev|{
                    let step=event_target_value(&ev).parse::<usize>().ok().and_then(|i|choices.with_value(|v|v.get(i).copied()));
                    plan.issue.set(None);plan.pending.set(step);
                }>
                <option value="">{hint}</option>{options}
            </select>
            <button class="primary" disabled=move||plan.pending.get().is_none()
                on:click=move |_|if let Some(step)=plan.pending.get_untracked(){plan.change(|d|d.commit(step))}>"Confirm"</button>
            <button on:click=move |_|plan.cancel()>"Cancel"</button>
        </div>
    }
}

fn estimate(plan: Planner, quote: Result<Upgrade, &'static str>) -> String {
    let q = match quote {
        Ok(q) => q,
        Err(reason) => return reason.into(),
    };
    let balance = match plan.balance() {
        Ok(n) if n >= q.cost => format!("{n} → {} caps", n - q.cost),
        Ok(n) => format!("Insufficient caps · {n} available"),
        Err(reason) => reason.into(),
    };
    format!(
        "L{} → L{} · Est. {} caps · {balance}",
        q.from,
        q.from + 1,
        q.cost
    )
}

fn upgrade_controls(selection: Selection) -> impl IntoView {
    let plan = selection.plan;
    let quote = Memo::new(move |_| {
        let i = selection.active.get().ok_or("Select a room")?;
        plan.draft.with(|d| d.quote(i))
    });
    let blocked = move || {
        plan.source.get().is_some()
            || !matches!((quote.get(),plan.balance()),(Ok(q),Ok(n)) if q.cost<=n)
    };
    let confirming = move || plan.upgrading.get().is_some();
    let confirm = move |_| {
        if let Some(q) = plan.upgrading.get_untracked() {
            plan.change(|d| d.upgrade(q, plan.budget.get_untracked()));
        }
    };
    view! {
        <div class="upgrade-row">
            <span role="status">{move||estimate(plan,quote.get())}</span>
            <button disabled=blocked hidden=confirming on:click=move |_|{
                plan.cancel();plan.upgrading.set(quote.get_untracked().ok());play(Cue::Select);
            }>"Upgrade"</button>
            <button class="primary" hidden=move||!confirming() disabled=blocked on:click=confirm>"Confirm upgrade"</button>
            <button hidden=move||!confirming() on:click=move |_|plan.cancel()>"Cancel"</button>
        </div>
    }
}

pub(super) fn toolbar(selection: Selection) -> impl IntoView {
    let plan = selection.plan;
    let active = selection.active;
    let lock = move || {
        active
            .get()
            .and_then(|i| plan.draft.with(|d| d.eligible(i).err()))
    };
    let feedback = move || {
        if let Some(message) = plan.issue.get() {
            return message.to_owned();
        }
        if let Some(step) = plan.pending.get() {
            return plan.draft.with(|d| describe(d.layout(), step));
        }
        if let Some(i) = plan.source.get() {
            return plan.draft.with(|d| {
                format!(
                    "Moving {} · Select a destination or press Esc",
                    label(&d.layout().rooms[i].kind)
                )
            });
        }
        if let Some(q) = plan.upgrading.get() {
            return plan.draft.with(|d| {
                format!(
                    "Upgrade {} #{}? · Preview only",
                    label(&d.layout().rooms[q.index].kind),
                    q.id
                )
            });
        }
        "Layout preview only · No download".to_owned()
    };
    view! {
        <div class="planner">
            <div class="plan-row" hidden=move||plan.source.get().is_some()>
                <small>"LAYOUT PREVIEW"</small>
                <button disabled=move||active.get().is_none()||lock().is_some()||plan.source.get().is_some()
                    on:click=move |_|if let Some(i)=active.get_untracked(){plan.start(i)}>"Move"</button>
                <button disabled=move||plan.count()==0 on:click=move |_|plan.history("undo")>"Undo"</button>
                <button disabled=move||!plan.draft.with(LayoutDraft::can_redo) on:click=move |_|plan.history("redo")>"Redo"</button>
                <button disabled=move||plan.count()==0&&!plan.draft.with(LayoutDraft::can_redo)
                    on:click=move |_|plan.change(|d|{d.reset();Ok(())})>"Reset layout"</button>
            </div>
            {move||plan.source.get().map(|_|destinations(plan))}
            <div class="plan-status" role="status">{feedback}</div>
            {upgrade_controls(selection)}
        </div>
    }
}

pub(super) fn targets(plan: Planner) -> impl IntoView {
    move || {
        plan.source.get().map(|source| {
            plan.draft.with_untracked(|d| {
                let span = d.layout().rooms[source].span();
                plan.options.get_value().into_iter().map(|step|{
                let (row,col)=step.to;
                let style=format!("grid-area:{} / {} / span 1 / span {span}",row+1,col+2);
                let caption=step.swap.map(|i|format!("Swap · {}",label(&d.layout().rooms[i].kind))).unwrap_or_else(||"Move here".into());
                let title=describe(d.layout(),step);
                view!{
                    <button class="landing-zone" style=style aria-label=title.clone() title=title
                        class:proposed=move||plan.pending.get()==Some(step)
                        on:dragover=move|ev|ev.prevent_default()
                        on:drop=move|ev|{ev.prevent_default();plan.propose(step.to)}
                        on:click=move |_|plan.propose(step.to)>{caption}</button>
                }
            }).collect_view()
            })
        })
    }
}
