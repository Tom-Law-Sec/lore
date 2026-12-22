//! Persistent client-side game state, API base URL resolution, & FSRS review deck.
//!
//! Backed by `window.localStorage` for synchronous startup, synced live against
//! `lore-api` (`/api/courses`, `/api/ai/providers`), and mirrored to IndexedDB
//! (`lore-offline-v1`) so the PWA keeps enrolled lessons and due reviews cached offline.

use leptos::prelude::*;
use lore_core::{
    AiProviderSettings, CloudStorageSettings, Course, CourseSchedule, GameState, Lesson, SrsCard,
    seed_sources, starter_cards_for_course,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;

use crate::offline;

const STORAGE_KEY: &str = "lore.game_state.v1";
const SRS_STORAGE_KEY: &str = "lore.srs_deck.v1";
const THEME_STORAGE_KEY: &str = "lore.theme.v1";
const AI_STORAGE_KEY: &str = "lore.ai_providers.v1";
const COURSE_DRAFT_KEY: &str = "lore.course_draft.v1";
const COURSES_STORAGE_KEY: &str = "lore.courses.v1";
const CLOUD_STORAGE_KEY: &str = "lore.cloud_storage.v1";
const WATCHED_VIDEOS_KEY: &str = "lore.watched_videos.v1";
const ONBOARDING_AI_KEY: &str = "lore.ai_setup_done.v1";
const SERVER_URL_KEY: &str = "lore.server_url.v1";

#[wasm_bindgen(inline_js = "
export function lore_storage_get(key) {
    try { return window.localStorage.getItem(key); } catch (_) { return null; }
}
export function lore_storage_set(key, val) {
    try {
        if (window.localStorage.getItem(key) !== val) {
            window.localStorage.setItem(key, val);
            window.loreProgressChanged?.(key);
        }
    } catch (_) {
        // A full device would otherwise lose the lesson without a word.
        if (document.querySelector('.storage-full')) return;
        const note = document.createElement('p');
        note.className = 'storage-full screen-notice';
        note.setAttribute('role', 'alert');
        note.textContent = 'Storage on this device is full. New progress is not being saved. Free some space, then reload.';
        document.body.prepend(note);
    }
}
export function lore_storage_set_aside(key) {
    try {
        window.localStorage.setItem(key + '.damaged', window.localStorage.getItem(key));
        // Without the shared base, sync takes the server copy instead of
        // reading the reset profile as something the learner did.
        for (const k of Object.keys(window.localStorage)) {
            if (k.startsWith('lore.sync.v1.')) window.localStorage.removeItem(k);
        }
        window.localStorage.removeItem(key);
    } catch (_) {}
}
export function lore_connect_progress(url, cb) {
    window.loreConnectProgress?.(url, cb);
}
export function lore_now_secs() {
    return Math.floor(Date.now() / 1000);
}
export function lore_apply_theme(mode) {
    try {
        const root = document.documentElement;
        if (mode === 'dark' || mode === 'light') {
            root.dataset.theme = mode;
        } else {
            delete root.dataset.theme;
        }
    } catch (_) {}
}
export function lore_default_server_url() {
    return '';
}
export function lore_fetch_json(url, method, bodyJson, timeoutMs, cb) {
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), timeoutMs);
    const opts = { method: method, signal: ctrl.signal, headers: {} };
    if (bodyJson !== null && bodyJson !== undefined && bodyJson !== '') {
        opts.headers['Content-Type'] = 'application/json';
        opts.body = bodyJson;
    }
    fetch(url, opts)
        .then(r => r.text().then(t => {
            clearTimeout(timer);
            cb(r.ok, r.status, t);
        }))
        .catch(err => {
            clearTimeout(timer);
            const msg = (err && err.name === 'AbortError')
                ? 'Request timed out — the AI model may still be busy.'
                : 'Could not reach lore-api server.';
            cb(false, 0, JSON.stringify({ error: msg }));
        });
}
")]
extern "C" {
    pub(crate) fn lore_storage_get(key: &str) -> Option<String>;
    pub(crate) fn lore_storage_set(key: &str, val: &str);
    fn lore_storage_set_aside(key: &str);
    fn lore_connect_progress(url: &str, cb: &Closure<dyn FnMut(String)>);
    pub fn lore_now_secs() -> f64;
    fn lore_apply_theme(mode: &str);
    fn lore_default_server_url() -> String;
    pub fn lore_fetch_json(
        url: &str,
        method: &str,
        body_json: &str,
        timeout_ms: u32,
        cb: &Closure<dyn FnMut(bool, u16, String)>,
    );
}

/// Resolve the full API URL using the user's server override (if set) or the default origin.
pub fn resolve_api_url(path: &str) -> String {
    let base = load_server_url();
    let trimmed = base.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        path.to_string()
    } else {
        format!("{trimmed}{path}")
    }
}

/// Extract a readable `{ "error": "..." }` message from an API response body.
pub fn extract_api_error(status: u16, body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body)
        && let Some(msg) = v
            .get("error")
            .and_then(|e| e.as_str())
            .filter(|s| !s.is_empty())
    {
        return msg.to_string();
    }
    if status == 0 {
        return "Could not reach lore-api server. Check your private network connection and server URL."
            .to_string();
    }
    if body.trim().is_empty() {
        format!("Server returned HTTP {status}.")
    } else {
        let snippet: String = body.chars().take(180).collect();
        format!("HTTP {status}: {snippet}")
    }
}

pub fn load_server_url() -> String {
    lore_storage_get(SERVER_URL_KEY)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(lore_default_server_url)
}

pub fn save_server_url(url: &str) {
    lore_storage_set(SERVER_URL_KEY, url.trim().trim_end_matches('/'));
}

#[derive(Clone, Copy)]
pub struct ServerUrlSignal(pub RwSignal<String>);

pub fn provide_server_url() -> RwSignal<String> {
    let sig = RwSignal::new(load_server_url());
    Effect::new(move |_| {
        save_server_url(&sig.get());
    });
    provide_context(ServerUrlSignal(sig));
    sig
}

pub fn use_server_url() -> RwSignal<String> {
    use_context::<ServerUrlSignal>()
        .expect("ServerUrlSignal provided in main()")
        .0
}

/// Read saved progress. Damaged data is set aside, never overwritten.
fn load_progress<T: serde::de::DeserializeOwned + Default>(key: &str) -> T {
    let Some(raw) = lore_storage_get(key) else {
        return T::default();
    };
    serde_json::from_str(&raw).unwrap_or_else(|_| {
        lore_storage_set_aside(key);
        T::default()
    })
}

/// Load `GameState` from `localStorage` and enforce 24-hour Streak Save
/// protection automatically.
pub fn load_game_state() -> GameState {
    let mut state: GameState = load_progress(STORAGE_KEY);
    let now = now_unix_secs();
    state.enforce_streak_saves(now);
    state.rollover_day(now);
    state
}

/// Persist `GameState` to `localStorage`.
pub fn save_game_state(state: &GameState) {
    if let Ok(json) = serde_json::to_string(state) {
        lore_storage_set(STORAGE_KEY, &json);
    }
}

/// Load the FSRS deck from `localStorage` (empty on fresh install until a course is enrolled).
pub fn load_srs_deck() -> Vec<SrsCard> {
    let mut deck: Vec<SrsCard> = load_progress(SRS_STORAGE_KEY);
    // Earlier versions filed every lesson card under a Japanese dictionary.
    for card in &mut deck {
        if card.card_id.starts_with("lesson-") && card.source_id == "src-jmdict" {
            card.source_id = "lesson".into();
        }
    }
    deck
}

/// Persist the FSRS deck to `localStorage` and mirror to IndexedDB.
pub fn save_srs_deck(deck: &[SrsCard]) {
    if let Ok(json) = serde_json::to_string(deck) {
        lore_storage_set(SRS_STORAGE_KEY, &json);
        offline::mirror_json("srs_deck", "deck", &json);
    }
}

/// Mirror checked study-book sources into IndexedDB for offline access.
pub fn cache_offline_bundle() {
    if let Ok(sources_json) = serde_json::to_string(&seed_sources()) {
        offline::mirror_json("study_book", "sources", &sources_json);
    }
}

/// Current UTC Unix timestamp in whole seconds.
pub fn now_unix_secs() -> i64 {
    lore_now_secs() as i64
}

/// Provide the shared `RwSignal<GameState>` and automatically persist updates.
pub fn provide_game_state() -> RwSignal<GameState> {
    let sig = RwSignal::new(load_game_state());
    Effect::new(move |_| {
        let snapshot = sig.get();
        save_game_state(&snapshot);
    });
    provide_context(sig);
    sig
}

/// Retrieve the shared `RwSignal<GameState>`.
pub fn use_game_state() -> RwSignal<GameState> {
    use_context::<RwSignal<GameState>>().expect("GameState context provided in main()")
}

/// Provide the shared `RwSignal<Vec<SrsCard>>` and sync to `localStorage` + IndexedDB.
pub fn provide_srs_deck() -> RwSignal<Vec<SrsCard>> {
    cache_offline_bundle();
    let sig = RwSignal::new(load_srs_deck());
    Effect::new(move |_| {
        let snapshot = sig.get();
        save_srs_deck(&snapshot);
    });
    provide_context(sig);
    sig
}

/// Retrieve the shared `RwSignal<Vec<SrsCard>>`.
pub fn use_srs_deck() -> RwSignal<Vec<SrsCard>> {
    use_context::<RwSignal<Vec<SrsCard>>>().expect("SRS deck context provided in main()")
}

/// Provide the shared theme preference (`"light" | "dark" | "system"`), defaulting
/// to `"light"` so existing screens and visual baselines match the references.
pub fn provide_theme() -> RwSignal<String> {
    let initial = lore_storage_get(THEME_STORAGE_KEY)
        .filter(|m| matches!(m.as_str(), "light" | "dark" | "system"))
        .unwrap_or_else(|| "light".to_string());
    lore_apply_theme(&initial);
    let sig = RwSignal::new(initial);
    Effect::new(move |_| {
        let mode = sig.get();
        lore_storage_set(THEME_STORAGE_KEY, &mode);
        lore_apply_theme(&mode);
    });
    provide_context(sig);
    sig
}

/// Retrieve the shared theme preference signal.
pub fn use_theme() -> RwSignal<String> {
    use_context::<RwSignal<String>>().expect("theme context provided in main()")
}

/// Non-secret draft of the most recently requested custom course (used by `/kit/:slug`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CustomCourseDraft {
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub level: String,
    pub daily_goal: String,
    #[serde(default)]
    pub schedule: Option<CourseSchedule>,
}

pub fn save_course_draft(draft: &CustomCourseDraft) {
    if let Ok(json) = serde_json::to_string(draft) {
        lore_storage_set(COURSE_DRAFT_KEY, &json);
    }
}

pub fn load_course_draft() -> Option<CustomCourseDraft> {
    lore_storage_get(COURSE_DRAFT_KEY).and_then(|raw| serde_json::from_str(&raw).ok())
}

/// Load non-secret AI provider metadata from `localStorage`.
/// Raw API keys are NEVER stored in browser storage.
pub fn load_ai_settings() -> AiProviderSettings {
    let mut settings: AiProviderSettings = lore_storage_get(AI_STORAGE_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    settings.normalize();
    settings
}

pub fn save_ai_settings(settings: &AiProviderSettings) {
    let mut sanitized = settings.clone();
    sanitized.normalize();
    if let Ok(json) = serde_json::to_string(&sanitized) {
        lore_storage_set(AI_STORAGE_KEY, &json);
    }
}

/// Provide the shared non-secret `RwSignal<AiProviderSettings>` and sync from `lore-api` on boot.
pub fn provide_ai_settings() -> RwSignal<AiProviderSettings> {
    let sig = RwSignal::new(load_ai_settings());
    Effect::new(move |_| {
        let snapshot = sig.get();
        save_ai_settings(&snapshot);
    });
    provide_context(sig);

    let url = resolve_api_url("/api/ai/providers");
    let cb = Closure::once(move |ok: bool, _status: u16, body: String| {
        if ok && let Ok(remote) = serde_json::from_str::<AiProviderSettings>(&body) {
            sig.set(remote);
        }
    });
    lore_fetch_json(&url, "GET", "", 6000, &cb);
    cb.forget();
    sig
}

/// Retrieve the shared `RwSignal<AiProviderSettings>`.
pub fn use_ai_settings() -> RwSignal<AiProviderSettings> {
    use_context::<RwSignal<AiProviderSettings>>().expect("AiProviderSettings provided in main()")
}

/// Enrolled courses + active selection persisted in `localStorage` and synced with `lore-api`.
/// Starts **empty** on fresh launch (zero hardcoded courses).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct CourseCatalog {
    pub active_course_id: String,
    pub courses: Vec<Course>,
}

impl CourseCatalog {
    pub fn is_empty(&self) -> bool {
        self.courses.is_empty()
    }

    pub fn ensure_seed(&mut self) {
        if !self.courses.is_empty() && !self.courses.iter().any(|c| c.id == self.active_course_id) {
            self.active_course_id = self.courses[0].id.clone();
        }
    }

    pub fn active_course_opt(&self) -> Option<Course> {
        self.courses
            .iter()
            .find(|c| c.id == self.active_course_id)
            .or_else(|| self.courses.first())
            .cloned()
    }

    pub fn active_course(&self) -> Course {
        self.active_course_opt().unwrap_or_else(|| Course {
            id: "lore-empty".to_string(),
            title: "Lore".to_string(),
            topic: String::new(),
            level: String::new(),
            library_items: vec![],
            kit_items: vec![],
            units: vec![],
        })
    }

    pub fn find_lesson(&self, lesson_id: &str) -> Option<(Course, Lesson)> {
        for c in &self.courses {
            for u in &c.units {
                if let Some(l) = u.lessons.iter().find(|l| l.id == lesson_id) {
                    return Some((c.clone(), l.clone()));
                }
            }
        }
        // Only resolve deep-links against the seed course for explicit numeric IDs (`1.1`, `2.3`, etc.).
        let seed = lore_core::course();
        for u in &seed.units {
            if let Some(l) = u.lessons.iter().find(|l| l.id == lesson_id) {
                return Some((seed.clone(), l.clone()));
            }
        }
        None
    }

    pub fn upsert_and_activate(&mut self, course: Course) {
        self.active_course_id = course.id.clone();
        if let Some(existing) = self.courses.iter_mut().find(|c| c.id == course.id) {
            *existing = course;
        } else {
            self.courses.push(course);
        }
    }

    pub fn upsert_preserve_active(&mut self, course: Course) {
        if let Some(existing) = self.courses.iter_mut().find(|c| c.id == course.id) {
            *existing = course;
        } else {
            if self.active_course_id.is_empty() {
                self.active_course_id = course.id.clone();
            }
            self.courses.push(course);
        }
    }
}

/// Helper to seed course-appropriate starter FSRS cards into the deck when enrolling a course.
pub fn seed_deck_for_course(deck: &RwSignal<Vec<SrsCard>>, course: &Course) {
    let prefix = format!("starter-{}-", course.id);
    let new_cards = starter_cards_for_course(course, now_unix_secs());
    deck.update(|list| {
        let already = list.iter().any(|c| {
            c.card_id.starts_with(&prefix)
                || (course.id == "jp-basics" && c.source_id.starts_with("src-"))
        });
        if !already {
            for card in new_cards {
                if !list.iter().any(|existing| existing.card_id == card.card_id) {
                    list.push(card);
                }
            }
        }
    });
}

#[derive(Clone, Copy)]
pub struct AiSetupDone(pub RwSignal<bool>);

pub fn provide_ai_setup_done() -> RwSignal<bool> {
    let initial = lore_storage_get(ONBOARDING_AI_KEY).as_deref() == Some("true");
    let sig = RwSignal::new(initial);
    Effect::new(move |_| {
        lore_storage_set(ONBOARDING_AI_KEY, if sig.get() { "true" } else { "false" });
    });
    provide_context(AiSetupDone(sig));
    sig
}

pub fn use_ai_setup_done() -> RwSignal<bool> {
    use_context::<AiSetupDone>()
        .expect("AiSetupDone provided in main()")
        .0
}

pub fn load_course_catalog() -> CourseCatalog {
    let mut catalog: CourseCatalog = lore_storage_get(COURSES_STORAGE_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    catalog.ensure_seed();
    catalog
}

pub fn save_course_catalog(catalog: &CourseCatalog) {
    if let Ok(json) = serde_json::to_string(catalog) {
        lore_storage_set(COURSES_STORAGE_KEY, &json);
    }
}

pub fn provide_course_catalog() -> RwSignal<CourseCatalog> {
    let sig = RwSignal::new(load_course_catalog());
    Effect::new(move |_| {
        let snapshot = sig.get();
        save_course_catalog(&snapshot);
    });
    provide_context(sig);

    // Sync real server-persisted courses from lore-api on startup.
    let url = resolve_api_url("/api/courses");
    let cb = Closure::once(move |ok: bool, _status: u16, body: String| {
        if ok && let Ok(remote_courses) = serde_json::from_str::<Vec<Course>>(&body) {
            // Only reconcile records known to be server-backed. Keep offline-only decks.
            let previous: Vec<String> = lore_storage_get("lore.remote_ids.v1")
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            let ids: Vec<_> = remote_courses.iter().map(|c| c.id.clone()).collect();
            if let Ok(value) = serde_json::to_string(&ids) {
                lore_storage_set("lore.remote_ids.v1", &value);
            }
            sig.update(|cat| {
                cat.courses
                    .retain(|c| !previous.contains(&c.id) || ids.contains(&c.id));
                if cat.courses.is_empty() {
                    cat.active_course_id.clear();
                }
                for rc in remote_courses {
                    cat.upsert_preserve_active(rc);
                }
                cat.ensure_seed();
            });
        }
    });
    lore_fetch_json(&url, "GET", "", 6000, &cb);
    cb.forget();
    sig
}

pub fn use_course_catalog() -> RwSignal<CourseCatalog> {
    use_context::<RwSignal<CourseCatalog>>().expect("CourseCatalog provided in main()")
}

/// Non-secret cloud storage settings (`Nextcloud`, `Google Drive`, `OneDrive`) + Piped URL.
pub fn load_storage_settings() -> CloudStorageSettings {
    let mut s: CloudStorageSettings = lore_storage_get(CLOUD_STORAGE_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    s.normalize();
    s
}

pub fn save_storage_settings(settings: &CloudStorageSettings) {
    let mut sanitized = settings.clone();
    sanitized.normalize();
    if let Ok(json) = serde_json::to_string(&sanitized) {
        lore_storage_set(CLOUD_STORAGE_KEY, &json);
    }
}

pub fn provide_storage_settings() -> RwSignal<CloudStorageSettings> {
    let sig = RwSignal::new(load_storage_settings());
    Effect::new(move |_| {
        let snapshot = sig.get();
        save_storage_settings(&snapshot);
    });
    provide_context(sig);
    sig
}

pub fn use_storage_settings() -> RwSignal<CloudStorageSettings> {
    use_context::<RwSignal<CloudStorageSettings>>()
        .expect("CloudStorageSettings provided in main()")
}

pub fn load_watched_videos() -> BTreeSet<String> {
    lore_storage_get(WATCHED_VIDEOS_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_watched_videos(set: &BTreeSet<String>) {
    if let Ok(json) = serde_json::to_string(set) {
        lore_storage_set(WATCHED_VIDEOS_KEY, &json);
    }
}

#[derive(Clone, Copy)]
pub struct Watched(pub RwSignal<BTreeSet<String>>);

#[derive(Deserialize)]
struct Progress {
    game: GameState,
    deck: Vec<SrsCard>,
    watched: BTreeSet<String>,
    active: String,
}

pub fn connect_progress() {
    let game = use_game_state();
    let deck = use_srs_deck();
    let catalog = use_course_catalog();
    let watched = RwSignal::new(load_watched_videos());
    provide_context(Watched(watched));
    Effect::new(move |_| save_watched_videos(&watched.get()));
    let cb = Closure::wrap(Box::new(move |json: String| {
        let Ok(mut p) = serde_json::from_str::<Progress>(&json) else {
            return;
        };
        let now = now_unix_secs();
        p.game.rollover_day(now);
        p.game.enforce_streak_saves(now);
        if game.get_untracked() != p.game {
            game.set(p.game);
        }
        if deck.get_untracked() != p.deck {
            deck.set(p.deck);
        }
        if watched.get_untracked() != p.watched {
            watched.set(p.watched);
        }
        if catalog.with_untracked(|cat| {
            cat.active_course_id != p.active && cat.courses.iter().any(|c| c.id == p.active)
        }) {
            catalog.update(|cat| cat.active_course_id = p.active);
        }
    }) as Box<dyn FnMut(String)>);
    lore_connect_progress(&resolve_api_url("/api/progress"), &cb);
    cb.forget();
}

type Checkpoints = std::collections::BTreeMap<String, (usize, usize, usize)>;

fn checkpoints() -> Checkpoints {
    lore_storage_get("lore.checkpoints.v1")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn checkpoint(id: &str, total: usize) -> (usize, usize) {
    checkpoints()
        .get(id)
        .filter(|&&(next, right, count)| count == total && next <= total && right <= next)
        .map(|&(next, right, _)| (next, right))
        .unwrap_or_default()
}

pub fn save_checkpoint(id: &str, next: usize, right: usize, total: usize) {
    let mut map = checkpoints();
    if next == 0 {
        map.remove(id);
    } else {
        map.insert(id.to_owned(), (next, right, total));
    }
    if let Ok(json) = serde_json::to_string(&map) {
        lore_storage_set("lore.checkpoints.v1", &json);
    }
}
