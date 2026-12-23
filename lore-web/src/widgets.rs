//! Home screen widgets on Android: act on what a widget tap asked for.
//! `widgets.js` talks to native code. Scheduling stays here, in one place.
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use lore_core::{ReviewRating, schedule_review};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::state::{use_course_catalog, use_srs_deck};

#[wasm_bindgen(inline_js = "
export function lore_widgets_listen(handler) {
    window.addEventListener('lore-widget', event => handler(event.detail));
    window.loreWidgetsReady?.();
}
export function lore_widgets_applied(ids) { window.loreWidgetsApplied?.(ids); }
")]
extern "C" {
    fn lore_widgets_listen(handler: &Closure<dyn Fn(String)>);
    fn lore_widgets_applied(ids: String);
}

#[derive(Deserialize)]
struct Review {
    id: String,
    card: String,
    rating: u8,
    ts: i64,
}

#[derive(Deserialize)]
struct Open {
    #[serde(default)]
    path: String,
    #[serde(default)]
    course: String,
    #[serde(default)]
    reviews: Vec<Review>,
}

/// Any app on the phone can start Lore with a path of its own, so only the
/// screens the widgets link to are followed.
fn widget_screen(path: &str) -> bool {
    matches!(
        path,
        "/" | "/study" | "/study/flashcards" | "/new-course" | "/pip"
    ) || path.strip_prefix("/lesson/").is_some_and(|id| {
        !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
    })
}

#[component]
pub fn WidgetLink() -> impl IntoView {
    let catalog = use_course_catalog();
    let deck = use_srs_deck();
    let navigate = use_navigate();
    let handler = Closure::<dyn Fn(String)>::new(move |json: String| {
        let Ok(open) = serde_json::from_str::<Open>(&json) else {
            return;
        };
        if !open.reviews.is_empty() {
            deck.update(|cards| {
                for review in &open.reviews {
                    let rating = match review.rating {
                        1 => ReviewRating::Again,
                        2 => ReviewRating::Hard,
                        4 => ReviewRating::Easy,
                        _ => ReviewRating::Good,
                    };
                    // A rating already applied, or older than a review made in
                    // the app, changes nothing.
                    if let Some(card) = cards.iter_mut().find(|c| {
                        c.card_id == review.card
                            && c.last_review_ts.is_none_or(|last| last < review.ts)
                    }) {
                        *card = schedule_review(card, rating, review.ts).0;
                    }
                }
            });
            let ids: Vec<&str> = open.reviews.iter().map(|r| r.id.as_str()).collect();
            lore_widgets_applied(serde_json::to_string(&ids).unwrap_or_default());
        }
        if catalog.with_untracked(|c| c.courses.iter().any(|x| x.id == open.course)) {
            catalog.update(|c| c.active_course_id = open.course.clone());
        }
        if widget_screen(&open.path) {
            navigate(&open.path, Default::default());
        }
    });
    lore_widgets_listen(&handler);
    // The app has one of these for as long as it runs.
    handler.forget();
}

#[test]
fn only_widget_screens_are_followed() {
    for ok in [
        "/",
        "/study/flashcards",
        "/lesson/1.1",
        "/lesson/rust-u1_l2",
    ] {
        assert!(widget_screen(ok), "{ok}");
    }
    for bad in [
        "",
        "//evil.example",
        "/\\evil.example",
        "/me",
        "/lesson/",
        "/lesson/a/b",
        "/lesson/a?x=1",
        "https://evil.example",
    ] {
        assert!(!widget_screen(bad), "{bad}");
    }
}
