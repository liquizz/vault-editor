use crate::audio::{Cue, play};
use leptos::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use vault_core::{InventoryChanges, Item, MAX_QUANTITY};

#[derive(Clone, Copy)]
pub struct Stock {
    items: StoredValue<Vec<Item>>,
    drafts: RwSignal<BTreeMap<usize, String>>,
}

fn quantity(text: &str) -> Option<usize> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|n| *n <= MAX_QUANTITY)
}

impl Stock {
    pub fn new(items: &[Item]) -> Self {
        Self {
            items: StoredValue::new(items.to_vec()),
            drafts: RwSignal::new(BTreeMap::new()),
        }
    }
    pub fn total(self) -> Option<usize> {
        let edits = self.edits()?;
        Some(self.items.with_value(|items| {
            items
                .iter()
                .enumerate()
                .map(|(idx, item)| edits.get(&idx).copied().unwrap_or(item.quantity))
                .sum()
        }))
    }
    pub fn reset(self) {
        self.drafts.set(BTreeMap::new())
    }
    pub fn edits(self) -> Option<InventoryChanges> {
        self.drafts.with(|d| {
            d.iter()
                .map(|(&idx, text)| Some((idx, quantity(text)?)))
                .collect()
        })
    }

    fn row(
        self,
        idx: usize,
        item: Item,
        invalidate: impl Fn() + Copy + Send + 'static,
    ) -> impl IntoView {
        let label = item.label();
        let start = item.quantity;
        let current = move || {
            self.drafts
                .with(|d| d.get(&idx).cloned())
                .unwrap_or_else(|| start.to_string())
        };
        let update = move |value: String| {
            invalidate();
            self.drafts.update(|d| {
                if quantity(&value) == Some(start) {
                    d.remove(&idx);
                } else {
                    d.insert(idx, value);
                }
            });
        };
        let control = if item.editable {
            let minus = format!("Remove one {label}");
            let plus = format!("Add one {label}");
            let name = format!("{label} quantity");
            view!{
                <div class="stepper">
                    <button aria-label=minus disabled=move||quantity(&current()).is_none_or(|q|q==0)
                        on:click=move |_|if let Some(q)=quantity(&current()){play(Cue::Select);update(q.saturating_sub(1).to_string())}>"−"</button>
                    <input aria-label=name inputmode="numeric" autocomplete="off" prop:value=current
                        aria-invalid=move||quantity(&current()).is_none().to_string()
                        on:input=move |ev|update(event_target_value(&ev))/>
                    <button aria-label=plus disabled=move||quantity(&current()).is_none_or(|q|q>=MAX_QUANTITY)
                        on:click=move |_|if let Some(q)=quantity(&current()){play(Cue::Select);update((q+1).to_string())}>"+"</button>
                </div>
            }.into_any()
        } else {
            view! {<span>{format!("{start} · Read only")}</span>}.into_any()
        };
        view! {
            <div class="stock-row">
                <div><strong>{label}</strong><span>{item.category.clone()}</span></div>
                {control}
            </div>
        }
    }

    pub fn pending(self, invalidate: impl Fn() + Copy + Send + 'static) -> impl IntoView {
        let pending = move || {
            self.drafts
                .get()
                .into_iter()
                .map(|(idx, text)| {
                    let item = self.items.with_value(|items| items[idx].clone());
                    let next = match quantity(&text) {
                        Some(0) => "Remove all".into(),
                        Some(n) => n.to_string(),
                        None => format!("Enter 0–{MAX_QUANTITY}"),
                    };
                    view! {<button class="change" on:click=move |_|{
                        invalidate();self.drafts.update(|d|{d.remove(&idx);});
                    }>{format!("{} · {} → {next} · Undo",item.label(),item.quantity)}</button>}
                })
                .collect_view()
        };
        view! {<div class="pending">{pending}</div>}
    }

    pub fn panel(self, invalidate: impl Fn() + Copy + Send + 'static) -> impl IntoView {
        let search = RwSignal::new(String::new());
        let category = RwSignal::new(String::new());
        let catalogue = RwSignal::new(false);
        let categories = self.items.with_value(|items| {
            items
                .iter()
                .map(|i| i.category.clone())
                .collect::<BTreeSet<_>>()
        });
        let rows = move || {
            let term = search.get().trim().to_lowercase();
            let filter = category.get();
            let all = catalogue.get();
            let visible = self.items.with_value(|items| {
                items
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| {
                        (all || i.quantity > 0)
                            && (filter.is_empty() || filter == i.category)
                            && (i.label().to_lowercase().contains(&term)
                                || i.id.to_lowercase().contains(&term))
                    })
                    .map(|(idx, i)| self.row(idx, i.clone(), invalidate))
                    .collect::<Vec<_>>()
            });
            if visible.is_empty() {
                view! {<p>"No items found. Try the catalog or another filter."</p>}.into_any()
            } else {
                visible.into_view().into_any()
            }
        };
        view! {
            <fieldset class="stock">
                <legend>"Inventory"</legend>
                <div class="filters">
                    <input type="search" aria-label="Search inventory" placeholder="Search inventory"
                        on:input=move|ev|search.set(event_target_value(&ev))/>
                    <select aria-label="Item category" on:change=move|ev|{play(Cue::Select);category.set(event_target_value(&ev))}>
                        <option value="">"All categories"</option>
                        {categories.into_iter().map(|c|view!{<option>{c}</option>}).collect_view()}
                    </select>
                </div>
                <button class="catalog" aria-pressed=move||catalogue.get().to_string()
                    on:click=move |_|{play(Cue::Select);catalogue.update(|v| *v = !*v)}>
                    {move||if catalogue.get(){"Hide catalog"}else{"Show catalog"}}
                </button>
                <div class="stock-list">{rows}</div>
                <p class="note">"Set a quantity to zero to remove it. Check your vault’s storage before adding items."</p>

            </fieldset>
        }
    }
}
