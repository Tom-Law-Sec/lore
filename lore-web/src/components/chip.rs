//! Selectable filter chip (plan §4.1, lore-02/07). Selected = teal fill/border.
//! Mirrors UI's `Chip` (button + `aria-pressed` + reactive `selected`).

use leptos::prelude::*;

#[component]
pub fn Chip(
    #[prop(into)] label: String,
    #[prop(optional, into)] selected: Signal<bool>,
    #[prop(optional, into)] on_click: Option<Callback<()>>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="chip"
            class:selected=move || selected.get()
            aria-pressed=move || selected.get().to_string()
            on:click=move |_| if let Some(cb) = on_click { cb.run(()) }
        >
            {label}
        </button>
    }
}
