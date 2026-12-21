//! Chunky 3D button (plan §4.1, lore-02/03/05 CTAs).
//!
//! Box model that reproduces the reference pixels: a 2px border in the fill
//! colour (invisible on the filled variants — the fill runs to the edge) plus a
//! 4px darker bottom "lip". With 14px vertical padding and 15px/1.2 label text
//! that yields a 48px visual fill + 4px lip = 52px total, matching lore-02/03.
//! Press = `translateY(4px)` + lip→0 over 80ms (user-initiated, so excluded
//! from CLS). Label text is a FIXED dark/white per variant (not `--ink`),
//! because `--ink` inverts in dark mode and would fail contrast on amber.

use icondata::Icon as IconData;
use leptos::prelude::*;
use leptos_icons::Icon;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Amber,
    Teal,
    Ghost,
}

impl ButtonVariant {
    fn class(self) -> &'static str {
        match self {
            ButtonVariant::Amber => "btn btn-amber",
            ButtonVariant::Teal => "btn btn-teal",
            ButtonVariant::Ghost => "btn btn-ghost",
        }
    }
}

#[component]
pub fn Button(
    #[prop(optional)] variant: ButtonVariant,
    #[prop(optional)] icon: Option<IconData>,
    #[prop(optional, into)] disabled: Signal<bool>,
    #[prop(optional, into)] on_click: Option<Callback<()>>,
    children: Children,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class=variant.class()
            disabled=move || disabled.get()
            on:click=move |_| if let Some(cb) = on_click { cb.run(()) }
        >
            {icon.map(|i| view! { <Icon icon=i/> })}
            <span>{children()}</span>
        </button>
    }
}
