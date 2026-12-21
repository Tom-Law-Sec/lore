//! Badge (plan §4.1, lore-04/07): proof badges (Sourced / Executed /
//! Community) and FREE/PAID tags. A small uppercase pill; tone picks the
//! fill/ink pair. Kept deliberately simple — exact badge art is screen-specific
//! and lands in a later phase.

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeTone {
    #[default]
    Neutral,
    Teal,
    Amber,
    Green,
}

impl BadgeTone {
    fn class(self) -> &'static str {
        match self {
            BadgeTone::Neutral => "badge badge-neutral",
            BadgeTone::Teal => "badge badge-teal",
            BadgeTone::Amber => "badge badge-amber",
            BadgeTone::Green => "badge badge-green",
        }
    }
}

#[component]
pub fn Badge(#[prop(into)] label: String, #[prop(optional)] tone: BadgeTone) -> impl IntoView {
    view! {
        <span class=tone.class()>{label}</span>
    }
}
