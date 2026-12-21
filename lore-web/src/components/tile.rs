//! Stat tile (plan §4.1, lore-05): XP / accuracy / time, teal/amber/green.
//! A tinted rounded block with a big value and a small caption.

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum TileTone {
    #[default]
    Teal,
    Amber,
    Green,
}

impl TileTone {
    fn class(self) -> &'static str {
        match self {
            TileTone::Teal => "tile tile-teal",
            TileTone::Amber => "tile tile-amber",
            TileTone::Green => "tile tile-green",
        }
    }
}

#[component]
pub fn Tile(
    #[prop(into)] value: String,
    #[prop(into)] label: String,
    #[prop(optional)] tone: TileTone,
) -> impl IntoView {
    view! {
        <div class=tone.class()>
            <span class="tile-value">{value}</span>
            <span class="tile-label">{label}</span>
        </div>
    }
}
