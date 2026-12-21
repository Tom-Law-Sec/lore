//! Text input (plan §4.1, lore-02/04): teal border, `--teal-tint` fill on
//! focus. Controlled via `RwSignal<String>` + `event_target_value` (the UI
//! `TextField` pattern). The wrapping `<label>` gives the field an accessible
//! name when a `label` is supplied.

use leptos::prelude::*;

#[component]
pub fn TextInput(
    value: RwSignal<String>,
    #[prop(optional)] label: Option<&'static str>,
    #[prop(optional)] placeholder: Option<&'static str>,
    #[prop(optional, into)] disabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <label class="text-input">
            {label.map(|l| view! { <span class="text-input-label">{l}</span> })}
            <input
                class="text-input-field"
                type="text"
                prop:value=move || value.get()
                placeholder=placeholder.unwrap_or("")
                disabled=move || disabled.get()
                on:input=move |ev| value.set(event_target_value(&ev))
            />
        </label>
    }
}
