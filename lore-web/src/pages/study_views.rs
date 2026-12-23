//! Interactive Study book generator views (LORE-BUILD.md §11, Phase 4).
//!
//! - `/study/flashcards` — FSRS review deck with flip, source explanation, and
//!   Again / Hard / Good / Easy scheduling.
//! - `/study/mindmap`    — deterministic inline SVG concept graph with citations.
//! - `/study/cheatsheet` — printable one-page reference table with citations.
//! - `/study/recap`      — spoken audio recap (browser `speechSynthesis` if
//!   available) with per-segment citations.

use leptos::prelude::*;
use lore_core::{
    ReviewRating, SourceCitation, cards_for_completed_lesson, due_cards, generate_audio_recap,
    generate_cheat_sheet, generate_mind_map, lesson_topic_for_card, pronunciation_for,
    reading_before_flip, schedule_review, seed_sources,
};
use wasm_bindgen::prelude::*;

use crate::components::Icon;
use crate::state::{
    lore_fetch_json, now_unix_secs, resolve_api_url, use_course_catalog, use_game_state,
    use_srs_deck,
};
use wasm_bindgen::closure::Closure;

#[wasm_bindgen(inline_js = "
export function lore_print_page() {
    try { window.print(); } catch (_) {}
}
export function lore_speak_text(text) {
    try {
        if (!('speechSynthesis' in window)) return false;
        window.speechSynthesis.cancel();
        const utt = new SpeechSynthesisUtterance(text);
        utt.lang = 'en-GB';
        window.speechSynthesis.speak(utt);
        return true;
    } catch (_) { return false; }
}
export function lore_stop_speech() {
    try {
        if ('speechSynthesis' in window) window.speechSynthesis.cancel();
    } catch (_) {}
}
")]
extern "C" {
    fn lore_print_page();
    fn lore_speak_text(text: &str) -> bool;
    fn lore_stop_speech();
}

fn find_source(source_id: &str) -> Option<SourceCitation> {
    seed_sources().into_iter().find(|s| s.id == source_id)
}

#[component]
fn StudySubHeader(title: &'static str, subtitle: &'static str) -> impl IntoView {
    view! {
        <div class="sub-header">
            <a href="/study" class="sub-back" aria-label="Back to Study">
                <Icon icon=icondata::LuChevronLeft />
            </a>
            <div class="sub-header-copy">
                <h1 class="screen-title">{title}</h1>
                <p class="screen-sub">{subtitle}</p>
            </div>
        </div>
    }
}

/// Interactive FSRS flashcards review session (`/study/flashcards`).
/// The plain-language side of a language card, short enough to draw.
fn picture_word(front: &str, back: &str) -> Option<String> {
    let foreign = |s: &str| s.chars().any(|c| c.is_alphabetic() && c > '\u{24F}');
    let word = match (foreign(front), foreign(back)) {
        (true, false) => back,
        (false, true) => front,
        _ => return None,
    };
    (word.chars().count() <= 60).then(|| word.to_string())
}

#[component]
fn WordArt(word: String) -> impl IntoView {
    let src = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let alt = word.clone();
    let word = StoredValue::new(word);
    let draw = move |redraw: bool| {
        busy.set(true);
        let body = serde_json::json!({"word": word.get_value(), "redraw": redraw}).to_string();
        let cb = Closure::once(move |ok: bool, _status: u16, body: String| {
            busy.try_set(false);
            let svg = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .filter(|_| ok)
                .and_then(|v| v["svg"].as_str().map(str::to_string));
            if let Some(svg) = svg {
                src.try_set(Some(format!(
                    "data:image/svg+xml;charset=utf-8,{}",
                    String::from(js_sys::encode_uri_component(&svg))
                )));
            }
        });
        lore_fetch_json(
            &resolve_api_url("/api/word-art"),
            "POST",
            &body,
            200_000,
            &cb,
        );
        cb.forget();
    };
    draw(false);
    view! {
        <div class="word-art" style="text-align:center">
            {move || src.get().map(|s| view! {
                <img src=s alt=alt.clone() width="180" height="180" data-testid="word-art"/>
            })}
            <button type="button" class="btn btn-ghost" disabled=move || busy.get() on:click=move |_| draw(true)>
                {move || match (busy.get(), src.with(Option::is_some)) {
                    (true, _) => "Drawing a picture…",
                    (false, true) => "Draw it again",
                    (false, false) => "Draw a picture",
                }}
            </button>
        </div>
    }
}

#[component]
pub fn FlashcardsView() -> impl IntoView {
    let deck = use_srs_deck();
    let catalog = use_course_catalog();
    let game_state = use_game_state();
    let flipped = RwSignal::new(false);
    let show_source = RwSignal::new(false);
    // Study links here with ?topic=<lesson id>.
    let selected_topic = RwSignal::new(
        leptos_router::hooks::use_query_map()
            .with_untracked(|q| q.get("topic"))
            .unwrap_or_else(|| "all".to_string()),
    );

    // Keep deck synced with any completed lessons in the active course.
    Effect::new(move |_| {
        let course = catalog.get().active_course();
        let completed = game_state.get().completed_lessons;
        let now = now_unix_secs();
        let mut additions = Vec::new();
        for unit in &course.units {
            for lesson in &unit.lessons {
                if completed.contains(&lesson.id) {
                    additions.extend(cards_for_completed_lesson(&course, &lesson.id, now));
                }
            }
        }
        if !additions.is_empty() {
            deck.update(|cards| {
                for card in additions {
                    if !cards
                        .iter()
                        .any(|existing| existing.card_id == card.card_id)
                    {
                        cards.push(card);
                    }
                }
            });
        }
    });

    let rate = move |card_id: String, rating: ReviewRating| {
        let now = now_unix_secs();
        deck.update(|cards| {
            if let Some(pos) = cards.iter().position(|c| c.card_id == card_id) {
                let (next, _) = schedule_review(&cards[pos], rating, now);
                cards[pos] = next;
            }
        });
        flipped.set(false);
        show_source.set(false);
    };

    view! {
        <div class="screen" data-testid="study-flashcards">
            <StudySubHeader
                title="Flashcards"
                subtitle="Spaced repetition (FSRS, target 90%)"
            />

            <div class="chip-row" data-testid="fc-topic-filters">
                <button
                    type="button"
                    data-testid="fc-topic-all"
                    class=move || if selected_topic.get() == "all" { "chip chip-selected" } else { "chip" }
                    on:click=move |_| {
                        selected_topic.set("all".to_string());
                        flipped.set(false);
                    }
                >
                    "All"
                </button>
                {move || {
                    let course = catalog.get().active_course();
                    let completed = game_state.get().completed_lessons;
                    course
                        .units
                        .into_iter()
                        .flat_map(|u| u.lessons.into_iter())
                        .filter(|l| completed.contains(&l.id))
                        .map(|l| {
                            let lid = l.id.clone();
                            let lid_click = lid.clone();
                            let lid_cls = lid.clone();
                            view! {
                                <button
                                    type="button"
                                    data-testid=format!("fc-topic-{lid}")
                                    class=move || {
                                        if selected_topic.get() == lid_cls {
                                            "chip chip-selected"
                                        } else {
                                            "chip"
                                        }
                                    }
                                    on:click=move |_| {
                                        selected_topic.set(lid_click.clone());
                                        flipped.set(false);
                                    }
                                >
                                    {l.title}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>

            {move || {
                let now = now_unix_secs();
                let current_deck = deck.get();
                let filter = selected_topic.get();
                let filtered: Vec<_> = if filter == "all" {
                    current_deck
                } else {
                    let prefix = format!("lesson-{filter}-");
                    current_deck
                        .into_iter()
                        .filter(|c| {
                            c.card_id.starts_with(&prefix)
                                || (!c.card_id.starts_with("lesson-")
                                    && lesson_topic_for_card(&c.card_id).0 == filter)
                        })
                        .collect()
                };
                let due = due_cards(&filtered, now);
                let due_count = due.len();

                let Some(card) = due.first().cloned().cloned() else {
                    return view! {
                        <div class="fc-done" data-testid="fc-empty">
                            <p class="fc-done-title">"All caught up!"</p>
                            <p class="screen-sub">
                                "No flashcards are due for this topic right now. Complete more lessons on Path to unlock additional cards."
                            </p>
                            <a href="/study" class="btn btn-amber complete-continue">"BACK TO STUDY"</a>
                        </div>
                    }
                    .into_any();
                };

                let source = find_source(&card.source_id);
                let reading = pronunciation_for(card.pronunciation.as_deref(), &card.front);
                let early = reading
                    .as_deref()
                    .is_some_and(|r| reading_before_flip(&card.front, &card.back, r));
                let cid_again = card.card_id.clone();
                let cid_hard = card.card_id.clone();
                let cid_good = card.card_id.clone();
                let cid_easy = card.card_id.clone();

                view! {
                    <div class="fc-meta">
                        <span class="pill-badge pill-orange" data-testid="fc-due-count">
                            {format!("{due_count} due")}
                        </span>
                        <span class="screen-sub">
                            {format!("Reps: {} · Unit {}", card.reps, card.unit_id)}
                        </span>
                    </div>

                    <div class="fc-card" data-testid="fc-card">
                        <p class="fc-front">{card.front.clone()}</p>
                        <div class="voice-tools" data-mode="practice" data-course=catalog.get().active_course().title.clone() data-text=card.front.clone()></div>
                        // Kept for after the flip when it would give the answer away.
                        {reading.clone().filter(|_| early).map(|r| view! {
                            <p class="fc-reading" data-testid="fc-reading">{r}</p>
                        })}
                        // The hint can hold the answer too, so it always waits.
                        {move || flipped.get().then(|| view! {
                            <div class="fc-answer" data-testid="fc-answer">
                                <p class="fc-back">{card.back.clone()}</p>
                                {reading.clone().filter(|_| !early).map(|r| view! {
                                    <p class="fc-reading" data-testid="fc-reading">{r}</p>
                                })}
                                {card.hint.clone().filter(|h| reading.as_deref() != Some(h.as_str())).map(|h| view! {
                                    <p class="fc-hint">{h}</p>
                                })}
                                <div class="voice-tools" data-text=card.back.clone()></div>
                                {picture_word(&card.front, &card.back).map(|word| view! { <WordArt word=word/> })}
                            </div>
                        })}
                    </div>

                    {source.is_some().then(|| view! {
                        <button
                            type="button"
                            class="feedback-sourced fc-source-btn"
                            data-testid="fc-source-toggle"
                            on:click=move |_| show_source.update(|v| *v = !*v)
                        >
                            <Icon icon=icondata::LuShieldCheck />
                            <span>"See source"</span>
                        </button>
                    })}

                    {move || {
                        if show_source.get() {
                            source.clone().map(|src| view! {
                                <div class="source-box" data-testid="fc-source-box">
                                    <p class="source-title">{src.title}</p>
                                    <p class="source-excerpt">{src.excerpt}</p>
                                    <div class="source-foot">
                                        <span class="pill-badge pill-neutral">{src.licence}</span>
                                        <a href=src.url target="_blank" rel="noopener noreferrer">
                                            "Open source"
                                        </a>
                                    </div>
                                </div>
                            })
                        } else {
                            None
                        }
                    }}

                    {move || {
                        if !flipped.get() {
                            view! {
                                <button
                                    type="button"
                                    class="btn btn-amber complete-continue"
                                    data-testid="fc-flip"
                                    on:click=move |_| flipped.set(true)
                                >
                                    "SHOW ANSWER"
                                </button>
                            }
                            .into_any()
                        } else {
                            let c1 = cid_again.clone();
                            let c2 = cid_hard.clone();
                            let c3 = cid_good.clone();
                            let c4 = cid_easy.clone();
                            view! {
                                <div class="fc-ratings" data-testid="fc-ratings">
                                    <button
                                        type="button"
                                        class="btn btn-wrong fc-rate-btn"
                                        on:click=move |_| rate(c1.clone(), ReviewRating::Again)
                                    >
                                        "Again"
                                    </button>
                                    <button
                                        type="button"
                                        class="btn btn-amber fc-rate-btn"
                                        on:click=move |_| rate(c2.clone(), ReviewRating::Hard)
                                    >
                                        "Hard"
                                    </button>
                                    <button
                                        type="button"
                                        class="btn btn-correct fc-rate-btn"
                                        data-testid="fc-rate-good"
                                        on:click=move |_| rate(c3.clone(), ReviewRating::Good)
                                    >
                                        "Good"
                                    </button>
                                    <button
                                        type="button"
                                        class="btn btn-teal fc-rate-btn"
                                        on:click=move |_| rate(c4.clone(), ReviewRating::Easy)
                                    >
                                        "Easy"
                                    </button>
                                </div>
                            }
                            .into_any()
                        }
                    }}
                }
                .into_any()
            }}
        </div>
    }
}

/// The built-in Japanese course. The concept map is drawn for its two units only.
pub const SEED_COURSE: &str = "jp-basics";

/// Deterministic inline SVG concept map (`/study/mindmap`).
#[component]
pub fn MindMapView() -> impl IntoView {
    let map = generate_mind_map(&lore_core::course());
    let selected = RwSignal::new(Some(map.nodes[0].clone()));

    let unit_nodes: Vec<_> = map
        .nodes
        .iter()
        .filter(|n| n.parent_id.as_deref() == Some("root"))
        .cloned()
        .collect();

    view! {
        <div class="screen" data-testid="study-mindmap">
            <StudySubHeader
                title="Mind map"
                subtitle="How units and lessons connect"
            />

            <div class="mindmap-card">
                <svg
                    class="mindmap-svg"
                    viewBox="0 0 360 320"
                    role="img"
                    aria-label="Course concept mind map"
                >
                    // Draw all edges first so lines always sit cleanly behind node boxes.
                    <line x1="180" y1="42" x2="90" y2="112" stroke="#E3E5EB" stroke-width="3" />
                    <line x1="180" y1="42" x2="270" y2="112" stroke="#E3E5EB" stroke-width="3" />
                    <line x1="90" y1="136" x2="90" y2="290" stroke="#E3E5EB" stroke-width="2.5" />
                    <line x1="270" y1="136" x2="270" y2="290" stroke="#E3E5EB" stroke-width="2.5" />

                    // Root node
                    {let root = map.nodes[0].clone();
                    let root_click = root.clone();
                    view! {
                        <g
                            class="mm-node"
                            on:click=move |_| selected.set(Some(root_click.clone()))
                        >
                            <rect x="98" y="16" width="164" height="44" rx="14" fill=root.colour.clone() />
                            <text x="180" y="43" text-anchor="middle" fill="#FFFFFF" font-size="14" font-weight="800">
                                {root.label}
                            </text>
                        </g>
                    }}

                    {unit_nodes
                        .into_iter()
                        .enumerate()
                        .map(|(u_idx, unit)| {
                            let ux = if u_idx == 0 { 90 } else { 270 };
                            let kids: Vec<_> = map
                                .nodes
                                .iter()
                                .filter(|n| n.parent_id.as_deref() == Some(unit.id.as_str()))
                                .cloned()
                                .collect();
                            let u_click = unit.clone();
                            let fg = if unit.colour == "#FFB020" { "#2B2D42" } else { "#FFFFFF" };
                            view! {
                                <g>
                                    {kids
                                        .into_iter()
                                        .enumerate()
                                        .map(|(k_idx, kid)| {
                                            let ky = 176 + (k_idx as i32) * 48;
                                            let k_click = kid.clone();
                                            let x_box = ux - 74;
                                            view! {
                                                <g
                                                    class="mm-node"
                                                    on:click=move |_| selected.set(Some(k_click.clone()))
                                                >
                                                    <rect
                                                        x=x_box
                                                        y=ky
                                                        width="148"
                                                        height="34"
                                                        rx="10"
                                                        fill="#FFFFFF"
                                                        stroke=kid.colour.clone()
                                                        stroke-width="2"
                                                    />
                                                    <text
                                                        x=ux
                                                        y=ky + 21
                                                        text-anchor="middle"
                                                        fill="#2B2D42"
                                                        font-size="12"
                                                        font-weight="700"
                                                    >
                                                        {kid.label}
                                                    </text>
                                                </g>
                                            }
                                        })
                                        .collect_view()}
                                    <g
                                        class="mm-node"
                                        on:click=move |_| selected.set(Some(u_click.clone()))
                                    >
                                        <rect
                                            x=ux - 76
                                            y="98"
                                            width="152"
                                            height="40"
                                            rx="12"
                                            fill=unit.colour.clone()
                                        />
                                        <text
                                            x=ux
                                            y="123"
                                            text-anchor="middle"
                                            fill=fg
                                            font-size="12"
                                            font-weight="800"
                                        >
                                            {unit.label}
                                        </text>
                                    </g>
                                </g>
                            }
                        })
                        .collect_view()}
                </svg>
            </div>

            {move || selected.get().map(|node| view! {
                <div class="source-box" data-testid="mm-source-box">
                    <p class="source-title">{node.label}</p>
                    <p class="source-excerpt">{node.source.excerpt}</p>
                    <div class="source-foot">
                        <span class="pill-badge pill-neutral">{node.source.title}</span>
                        <a href=node.source.url target="_blank" rel="noopener noreferrer">
                            "Open source"
                        </a>
                    </div>
                </div>
            })}
        </div>
    }
}

/// Printable one-page cheat sheet (`/study/cheatsheet`).
#[component]
pub fn CheatSheetView() -> impl IntoView {
    let catalog = use_course_catalog();
    let game_state = use_game_state();
    let course = catalog.get_untracked().active_course();
    let rows: Vec<_> = if course.id == SEED_COURSE {
        generate_cheat_sheet(&course)
            .entries
            .into_iter()
            .map(|e| {
                let source = Some((e.source.url, e.source.title));
                (e.phrase, e.reading, e.meaning, e.usage, source)
            })
            .collect()
    } else {
        let done = game_state.get_untracked().completed_lessons;
        course
            .units
            .iter()
            .flat_map(|u| &u.lessons)
            .filter(|l| done.contains(&l.id))
            .flat_map(|l| &l.teach_cards)
            .map(|c| {
                let usage = match c.key_points.first() {
                    Some(point) => point.clone(),
                    None => c.explanation.split_inclusive(". ").take(2).collect(),
                };
                let example = c.example_code_or_phrase.clone().unwrap_or_default();
                (c.title.clone(), String::new(), example, usage, None)
            })
            .collect()
    };

    view! {
        <div class="screen cheat-sheet" data-testid="study-cheatsheet">
            <StudySubHeader
                title="Cheat sheet"
                subtitle="Key points from your finished lessons, ready to print"
            />
            {rows.is_empty().then(|| view! {
                <p class="screen-notice">"Finish a lesson and its key points appear here."</p>
            })}

            <button
                type="button"
                class="btn btn-teal no-print"
                on:click=move |_| lore_print_page()
            >
                <Icon icon=icondata::LuPrinter />
                " PRINT SHEET"
            </button>

            <div class="cheat-list">
                {rows
                    .into_iter()
                    .map(|(phrase, reading, meaning, usage, source)| view! {
                        <div class="cheat-row" data-testid="cheat-row">
                            <div class="cheat-head">
                                <span class="cheat-phrase">{phrase}</span>
                                <span class="cheat-reading">{reading}</span>
                            </div>
                            <p class="cheat-meaning" style="white-space:pre-wrap">{meaning}</p>
                            <p class="cheat-usage">{usage}</p>
                            {source.map(|(url, title)| view! {
                                <a
                                    href=url
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    class="cheat-source-link"
                                >
                                    {format!("Source: {title}")}
                                </a>
                            })}
                        </div>
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

/// Cited audio recap (`/study/recap`).
#[component]
pub fn AudioRecapView() -> impl IntoView {
    let recap = generate_audio_recap(&lore_core::course());
    let status = RwSignal::new(None::<String>);

    view! {
        <div class="screen" data-testid="study-recap">
            <StudySubHeader
                title="Audio recap"
                subtitle="Short spoken summary · every claim cited"
            />

            <div class="recap-list">
                {recap
                    .segments
                    .into_iter()
                    .map(|seg| {
                        let text_play = seg.spoken_text.clone();
                        let heading = seg.heading.clone();
                        view! {
                            <div class="recap-card" data-testid="recap-segment">
                                <div class="recap-head">
                                    <p class="recap-title">{heading}</p>
                                    <button
                                        type="button"
                                        class="btn btn-teal recap-play-btn"
                                        on:click=move |_| {
                                            let ok = lore_speak_text(&text_play);
                                            status.set(Some(if ok {
                                                "Playing via browser speech synthesis.".into()
                                            } else {
                                                "Speech unavailable in this browser — read below.".into()
                                            }));
                                        }
                                    >
                                        <Icon icon=icondata::LuVolume2 />
                                    </button>
                                </div>
                                <p class="recap-text">{seg.spoken_text}</p>
                                <div class="source-foot">
                                    <span class="pill-badge pill-green">"Sourced"</span>
                                    <a href=seg.source.url target="_blank" rel="noopener noreferrer">
                                        {seg.source.title}
                                    </a>
                                </div>
                            </div>
                        }
                    })
                    .collect_view()}
            </div>

            <button
                type="button"
                class="btn btn-ghost"
                on:click=move |_| {
                    lore_stop_speech();
                    status.set(Some("Stopped.".into()));
                }
            >
                "STOP AUDIO"
            </button>

            {move || status.get().map(|s| view! {
                <p class="screen-notice" role="status">{s}</p>
            })}
        </div>
    }
}
