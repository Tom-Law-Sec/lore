//! AppShell (plan §4.2, lore-01): TopBar + scrollable content + BottomTabBar.
//!
//! Layout: a flex column filling the dynamic viewport (`100dvh`) inside the
//! `.lore-app` mobile canvas (max-width 430px, centred). The top bar and tab
//! bar are fixed-height; the content area scrolls between them. The active tab
//! is owned here so the tab bar stays controlled and ready for routing in a
//! later phase (Phase 1 has no router — the gallery is the only content).

use leptos::prelude::*;
use leptos_router::hooks::{use_location, use_navigate};

use crate::components::{BottomTabBar, InAppNotificationBanner, PipHelpDrawer, Tab, TopBar};
use crate::state::use_game_state;

fn tab_from_path(path: &str) -> Tab {
    match path {
        "/study" => Tab::Study,
        "/library" => Tab::Library,
        "/pip" => Tab::Pip,
        "/me" => Tab::Me,
        _ => Tab::Path,
    }
}

fn path_for_tab(tab: Tab) -> &'static str {
    match tab {
        Tab::Path => "/",
        Tab::Study => "/study",
        Tab::Library => "/library",
        Tab::Pip => "/pip",
        Tab::Me => "/me",
    }
}

#[component]
pub fn AppShell(#[prop(default = false)] demo_stats: bool, children: Children) -> impl IntoView {
    let location = use_location();
    let navigate = use_navigate();
    let game_state = use_game_state();

    let active = RwSignal::new(tab_from_path(&location.pathname.get_untracked()));
    let pip_drawer_open = RwSignal::new(false);
    Effect::new(move |_| {
        active.set(tab_from_path(&location.pathname.get()));
    });
    let pip_context = Signal::derive(move || match active.get() {
        Tab::Study => "Study book & flashcards".to_string(),
        Tab::Library => "Curated learning resources".to_string(),
        Tab::Me => "Progress & daily goals".to_string(),
        Tab::Pip => "Pip tutor studio".to_string(),
        Tab::Path => "Current course path".to_string(),
    });

    let on_select = Callback::new(move |tab: Tab| {
        active.set(tab);
        navigate(path_for_tab(tab), Default::default());
    });

    let top_bar = if demo_stats {
        view! { <TopBar/> }.into_any()
    } else {
        view! {
            <TopBar
                streak=Signal::derive(move || game_state.get().streak as i32)
                gems=Signal::derive(move || game_state.get().gems as i32)
                energy=Signal::derive(move || game_state.get().energy as i32)
                interactive_switcher=true
            />
        }
        .into_any()
    };

    view! {
        <div class="lore-app app-shell">
            {top_bar}
            <main class="app-content">
                {(!demo_stats).then(|| view! { <InAppNotificationBanner/> })}
                {children()}
            </main>
            <BottomTabBar
                active=active.read_only()
                on_select=on_select
            />
            {(!demo_stats).then(|| view! {
                {move || (active.get() != Tab::Pip).then(|| view! {
                    <button
                        type="button"
                        class="pip-fab"
                        data-testid="fab-tap-pip"
                        aria-label="Ask Pip for help"
                        title="Ask Pip for a guided diagram or hint"
                        on:click=move |_| pip_drawer_open.set(true)
                    >
                        <svg width="26" height="26" viewBox="0 0 104 104" aria-hidden="true">
                            <circle cx="52" cy="52" r="34" fill="#2E2A5A" />
                            <path d="M80 44l20 10H80z" fill="#F5A524" />
                            <path d="M80 54h20l-20 8z" fill="#D9861A" />
                            <circle cx="62" cy="48" r="10" fill="#FFFFFF" />
                            <circle cx="64" cy="48" r="6" fill="#14B8A6" />
                            <circle cx="65" cy="48" r="3" fill="#0B0A1A" />
                        </svg>
                    </button>
                })}
                <PipHelpDrawer open=pip_drawer_open context_label=pip_context />
            })}
        </div>
    }
}
