//! Checkbox (plan §4.1, lore-03): teal `--teal` accent.
//!
//! Uses a native `<input type=checkbox>` with `accent-color: var(--teal)` so it
//! stays accessible (keyboard, TalkBack, forced-colors) while matching the
//! reference. Controlled via `RwSignal<bool>` + `event_target_checked`
//! (the UI `Toggle` pattern).

use leptos::prelude::*;

#[component]
pub fn Checkbox(
    label: &'static str,
    value: RwSignal<bool>,
    #[prop(optional, into)] disabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <label class="checkbox">
            <input
                type="checkbox"
                prop:checked=move || value.get()
                disabled=move || disabled.get()
                on:change=move |ev| value.set(event_target_checked(&ev))
            />
            <span class="checkbox-label">{label}</span>
        </label>
    }
}
