//! Lore web entry point (Leptos CSR).
//!
//! Phase 2 task 3: client-side routing (plan §6). `/` renders the main app
//! (the Path entry, §6.2), `/gallery` the component gallery (dev only), and
//! `/lesson/:lesson_id` the lesson player. The main-app routes are wrapped in
//! `AppShell` (TopBar + BottomTabBar); the lesson player uses its own focused
//! header and hides the tab bar (lore-04 shows no tab bar in the lesson state).

mod components;
mod offline;
mod pages;
mod state;
mod widgets;

use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;

use components::AppShell;
use pages::{
    AiSettingsPage, AudioRecapView, CheatSheetView, FlashcardsView, Gallery, LabsPage,
    LessonPlayer, LibraryPage, MePage, MindMapView, NewCoursePage, PathEntry, PipTutorPage,
    StorageSettingsPage, StudyPage, VideoClipsView, YourKitPage,
};
use state::{
    provide_ai_settings, provide_ai_setup_done, provide_course_catalog, provide_game_state,
    provide_server_url, provide_srs_deck, provide_storage_settings, provide_theme,
    use_course_catalog,
};

#[component]
fn HomeGate() -> impl IntoView {
    let catalog = use_course_catalog();
    // Rebuild only on the first course. Each finished unit changes the catalog.
    let empty = Memo::new(move |_| catalog.with(|c| c.is_empty()));
    view! {
        {move || {
            if empty.get() {
                view! { <NewCoursePage first_launch=true /> }.into_any()
            } else {
                view! { <AppShell><PathEntry/></AppShell> }.into_any()
            }
        }}
    }
}

#[wasm_bindgen::prelude::wasm_bindgen(
    inline_js = "export function wait_for_server(start){window.loreBoot(start);}"
)]
extern "C" {
    fn wait_for_server(start: wasm_bindgen::JsValue);
}
fn main() {
    wait_for_server(wasm_bindgen::closure::Closure::once_into_js(start_app));
}
fn start_app() {
    console_error_panic_hook::set_once();
    mount_to_body(|| {
        provide_theme();
        provide_server_url();
        provide_ai_settings();
        provide_ai_setup_done();
        provide_storage_settings();
        provide_course_catalog();
        provide_game_state();
        provide_srs_deck();
        state::connect_progress();
        view! {
            <Router>
                <widgets::WidgetLink/>
                <Routes
                    fallback=move || view! {
                        <div class="lore-app not-found">
                            <p>"Page not found."</p>
                            <a href="/">"Back to Path"</a>
                        </div>
                    }
                >
                    <Route path=path!("/") view=HomeGate/>
                    <Route path=path!("/lore") view=HomeGate/>
                    <Route path=path!("/lore/") view=HomeGate/>
                    <Route
                        path=path!("/study")
                        view=move || view! { <AppShell><StudyPage/></AppShell> }
                    />
                    <Route
                        path=path!("/study/flashcards")
                        view=move || view! { <AppShell><FlashcardsView/></AppShell> }
                    />
                    <Route
                        path=path!("/study/mindmap")
                        view=move || view! { <AppShell><MindMapView/></AppShell> }
                    />
                    <Route
                        path=path!("/study/cheatsheet")
                        view=move || view! { <AppShell><CheatSheetView/></AppShell> }
                    />
                    <Route
                        path=path!("/study/recap")
                        view=move || view! { <AppShell><AudioRecapView/></AppShell> }
                    />
                    <Route
                        path=path!("/study/videos")
                        view=move || view! { <AppShell><VideoClipsView/></AppShell> }
                    />
                    <Route
                        path=path!("/library")
                        view=move || view! { <AppShell><LibraryPage/></AppShell> }
                    />
                    <Route
                        path=path!("/pip")
                        view=move || view! { <AppShell><PipTutorPage/></AppShell> }
                    />
                    <Route
                        path=path!("/me")
                        view=move || view! { <AppShell><MePage/></AppShell> }
                    />
                    <Route
                        path=path!("/labs")
                        view=move || view! { <AppShell><LabsPage/></AppShell> }
                    />
                    <Route
                        path=path!("/settings/ai")
                        view=move || view! { <AppShell><AiSettingsPage/></AppShell> }
                    />
                    <Route
                        path=path!("/settings/storage")
                        view=move || view! { <AppShell><StorageSettingsPage/></AppShell> }
                    />
                    // Component gallery (Phase 1 dev page, keeps demo TopBar stats for baseline stability).
                    <Route
                        path=path!("/gallery")
                        view=move || view! { <AppShell demo_stats=true><Gallery/></AppShell> }
                    />
                    // Lesson player — no AppShell (focused header, no tab bar).
                    <Route path=path!("/lesson/:lesson_id") view=LessonPlayer/>
                    <Route path=path!("/practice/:mode") view=LessonPlayer/>
                    // Onboarding & Course Kit — standalone focused screens (lore-02, lore-03).
                    <Route path=path!("/new-course") view=move || view! { <NewCoursePage/> }/>
                    <Route path=path!("/kit/:course_id") view=YourKitPage/>
                </Routes>
            </Router>
        }
    });
}
