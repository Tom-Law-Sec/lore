//! Lightweight in-app notifications (LORE-BUILD.md §15 — never `ntfy`).
//!
//! Shows a dismissible banner at the top of the scrolling content area when
//! daily quests are ready to claim or FSRS cards are due. Rendered inside
//! `AppShell` only when `!demo_stats` so `/gallery` baselines stay untouched.

use leptos::prelude::*;
use lore_core::due_cards;

use crate::components::Icon;
use crate::state::{now_unix_secs, use_game_state, use_srs_deck};

#[component]
pub fn InAppNotificationBanner() -> impl IntoView {
    let dismissed = RwSignal::new(false);
    let game_state = use_game_state();
    let srs_deck = use_srs_deck();

    view! {
        {move || {
            if dismissed.get() {
                return ().into_any();
            }
            let claimable = game_state
                .get()
                .daily_quests
                .iter()
                .filter(|q| q.is_complete() && !q.claimed)
                .count();
            let due = due_cards(&srs_deck.get(), now_unix_secs()).len();

            let (msg, href) = if claimable > 0 {
                (
                    format!(
                        "{claimable} daily quest{} ready to claim",
                        if claimable == 1 { "" } else { "s" }
                    ),
                    "/me",
                )
            } else if due > 0 {
                (format!("{due} review cards due today"), "/study/flashcards")
            } else {
                return ().into_any();
            };

            view! {
                <div class="inapp-banner" role="status" data-testid="inapp-banner">
                    <a href=href class="inapp-banner-link">
                        <span class="inapp-banner-icon"><Icon icon=icondata::LuBell /></span>
                        <span>{msg}</span>
                    </a>
                    <button
                        type="button"
                        class="inapp-banner-close"
                        aria-label="Dismiss notification"
                        on:click=move |_| dismissed.set(true)
                    >
                        <Icon icon=icondata::LuX />
                    </button>
                </div>
            }
            .into_any()
        }}
    }
}
