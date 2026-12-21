//! BottomTabBar (plan §4.2, lore-01). 5 tabs: Path, Study, Library, Pip, Me.
//! Gemini Q2: `height: 68px` (+ safe-area inset), `1px solid --line` top border,
//! 5 equal tabs. Active pill: `border-radius: 12px`, `2px solid --amber`, fill
//! `--cream` `#FFF4DC`, label `--amber-text` `#8A5A00`.
//!
//! Tab icon colours were pixel-confirmed COLORED (not muted) in lore-01:
//! Path `#FFB020`, Study `#FF7A45`, Library `#14B8A6`, Pip `#2E2A5A`+beak
//! `#F5A524`, Me `#7C5CFF`. Inactive labels are `--muted`.
//!
//! Icon style: Lucide STROKE for Path/Study/Library/Me per the approved plan
//! §4/§10-Q5; the reference reads as filled — discrepancy flagged to Gemini.
//! The Pip tab uses a custom inline Pip-head SVG (plan §4.1: custom SVG is
//! reserved for Pip + the BottomTabBar Pip-head). Simplified here; the exact
//! Pip component lands in task 5.

use leptos::prelude::*;
use leptos_icons::Icon;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Tab {
    #[default]
    Path,
    Study,
    Library,
    Pip,
    Me,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Path, Tab::Study, Tab::Library, Tab::Pip, Tab::Me];

    fn label(self) -> &'static str {
        match self {
            Tab::Path => "Path",
            Tab::Study => "Study",
            Tab::Library => "Library",
            Tab::Pip => "Pip",
            Tab::Me => "Me",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Tab::Path => "tab-path",
            Tab::Study => "tab-study",
            Tab::Library => "tab-library",
            Tab::Pip => "tab-pip",
            Tab::Me => "tab-me",
        }
    }
}

/// Simplified Pip head for the tab bar (crest + head + beak + jaw + eye),
/// cropped from pip-states.html. Refined by the full Pip component in task 5.
#[component]
fn PipHeadIcon() -> impl IntoView {
    view! {
        <svg class="pip-head" viewBox="38 10 62 44" aria-hidden="true">
            <path d="M44 20l-6-8 10 4z" fill="#2E2A5A"/>
            <circle cx="60" cy="32" r="19" fill="#2E2A5A"/>
            <path d="M76 26l22 9H76z" fill="#F5A524"/>
            <path d="M76 35h22l-22 7z" fill="#D9861A"/>
            <circle cx="67" cy="29" r="6" fill="#FFFFFF"/>
            <circle cx="68" cy="29" r="2.6" fill="#0B0A1A"/>
        </svg>
    }
}

fn tab_icon(tab: Tab) -> AnyView {
    match tab {
        // Gemini review 2026-12-19: lore-01-path.png shows a HOUSE for the Path
        // tab (not the navigation arrow/triangle).
        Tab::Path => view! { <Icon icon=icondata::LuHouse/> }.into_any(),
        Tab::Study => view! { <Icon icon=icondata::LuNotebookText/> }.into_any(),
        Tab::Library => view! { <Icon icon=icondata::LuLibraryBig/> }.into_any(),
        Tab::Pip => view! { <PipHeadIcon/> }.into_any(),
        Tab::Me => view! { <Icon icon=icondata::LuUser/> }.into_any(),
    }
}

#[component]
pub fn BottomTabBar(active: ReadSignal<Tab>, on_select: Callback<Tab>) -> impl IntoView {
    view! {
        <nav class="tabbar" aria-label="Primary">
            {Tab::ALL
                .into_iter()
                .map(|tab| {
                    let is_active = move || active.get() == tab;
                    view! {
                        <button
                            type="button"
                            class=move || {
                                let mut c = String::from("tab ");
                                c.push_str(tab.class());
                                if is_active() {
                                    c.push_str(" tab-active");
                                }
                                c
                            }
                            aria-current=move || if is_active() { "page" } else { "false" }
                            on:click=move |_| on_select.run(tab)
                        >
                            <span class="tab-icon">{tab_icon(tab)}</span>
                            <span class="tab-label">{tab.label()}</span>
                        </button>
                    }
                })
                .collect_view()}
        </nav>
    }
}
