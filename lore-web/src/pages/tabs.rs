//! Remaining bottom-tab screens (LORE-BUILD.md §11, §13, §15):
//! - `StudyPage` (`lore-06-study.png`): 6 generator tiles + prompt box + study book items
//! - `LibraryPage` (`lore-07-library.png`): filter chips + vetted external resources
//! - `PipTutorPage`: interactive Pip companion with hints-first quick prompts
//! - `MePage`: streak, XP, daily goal progress, claimable daily quests, practice days

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use lore_core::{
    CheckInStatus, CourseLibraryItem, PipTutorReply, PipTutorRequest, StudyRequestKind, due_cards,
    route_study_prompt,
};
use wasm_bindgen::closure::Closure;

use crate::components::{Icon, Pip, PipState, PipTrigger, VisualDiagramView};
use crate::state::{
    extract_api_error, lore_fetch_json, now_unix_secs, resolve_api_url, use_course_catalog,
    use_game_state, use_srs_deck, use_theme,
};

#[component]
pub fn StudyPage() -> impl IntoView {
    let query = RwSignal::new(String::new());
    let notice = RwSignal::new(None::<String>);
    let navigate = use_navigate();
    let catalog = use_course_catalog();
    let game_state = use_game_state();
    let srs_deck = use_srs_deck();
    let due_count = Memo::new(move |_| {
        let now = now_unix_secs();
        due_cards(&srs_deck.get(), now).len()
    });

    // Clean 2×2 grid: Audio recap removed for language pronunciation accuracy.
    let tiles = [
        (
            "Flashcards",
            "Unlocked from completed lessons",
            "tint-orange",
            "lu-layers",
            "/study/flashcards",
        ),
        (
            "Quiz",
            "Mix completed lessons",
            "tint-teal",
            "lu-help",
            "/practice/mix-5",
        ),
        (
            "Mind map",
            "See how it connects",
            "tint-purple",
            "lu-share",
            "/study/mindmap",
        ),
        (
            "Cheat sheet",
            "One page, printable",
            "tint-neutral",
            "lu-file",
            "/study/cheatsheet",
        ),
    ];

    let has_map = move || catalog.with(|c| c.active_course().id == super::study_views::SEED_COURSE);
    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let q = query.get_untracked();
        if q.trim().is_empty() {
            return;
        }
        if ["mistake", "missed", "wrong"]
            .iter()
            .any(|w| q.to_lowercase().contains(w))
        {
            navigate("/practice/missed", Default::default());
            return;
        }
        let target = match route_study_prompt(&q) {
            StudyRequestKind::Flashcards => "/study/flashcards",
            StudyRequestKind::Checkpoint { .. } => {
                let unit = q
                    .split(|c: char| !c.is_ascii_digit())
                    .find_map(|s| s.parse::<usize>().ok())
                    .unwrap_or(1);
                navigate(&format!("/practice/unit-{unit}"), Default::default());
                return;
            }
            StudyRequestKind::MindMap if has_map() => "/study/mindmap",
            StudyRequestKind::MindMap => {
                notice.set(Some(
                    "There is no mind map for this course. Ask Pip for a diagram of any topic."
                        .into(),
                ));
                return;
            }
            StudyRequestKind::AudioRecap => {
                notice.set(Some(
                    "Audio recap was removed for language accuracy — opening flashcards.".into(),
                ));
                "/study/flashcards"
            }
            StudyRequestKind::CheatSheet => "/study/cheatsheet",
            StudyRequestKind::Quiz { .. } => {
                let n = q
                    .split(|c: char| !c.is_ascii_digit())
                    .find_map(|s| s.parse::<usize>().ok())
                    .unwrap_or(5)
                    .clamp(1, 20);
                navigate(&format!("/practice/mix-{n}"), Default::default());
                return;
            }
        };
        query.set(String::new());
        navigate(target, Default::default());
    };

    view! {
        <div class="screen" data-testid="study-page">
            <div class="screen-head">
                <div>
                    <h1 class="screen-title">"Study"</h1>
                    <p class="screen-sub">
                        {move || {
                            let c = catalog.get().active_course();
                            let completed = game_state.get().completed_lessons;
                            let total_lessons: usize = c.units.iter().map(|u| u.lessons.len()).sum();
                            let done = c
                                .units
                                .iter()
                                .flat_map(|u| u.lessons.iter())
                                .filter(|l| completed.contains(&l.id))
                                .count();
                            format!("Study book · {done} / {total_lessons} lessons unlocked")
                        }}
                    </p>
                </div>
                <span class="course-chip">
                    {move || catalog.get().active_course().title}
                </span>
            </div>

            <super::practice::StudyTools/>

            <div class="study-grid">
                {move || tiles
                    .into_iter()
                    .filter(|t| t.4 != "/study/mindmap" || has_map())
                    .map(|(title, sub, tone, kind, href)| {
                        let icon = match kind {
                            "lu-layers" => view! { <Icon icon=icondata::LuCopy /> }.into_any(),
                            "lu-help" => view! { <Icon icon=icondata::LuCircleHelp /> }.into_any(),
                            "lu-share" => view! { <Icon icon=icondata::LuGitFork /> }.into_any(),
                            _ => view! { <Icon icon=icondata::LuFileText /> }.into_any(),
                        };
                        view! {
                            <a href=href class="study-tile">
                                <span class=format!("study-tile-icon {tone}")>{icon}</span>
                                <span class="study-tile-title">{title}</span>
                                <span class="study-tile-sub">{sub}</span>
                            </a>
                        }
                    })
                    .collect_view()}
            </div>

            <form class="study-ask" on:submit=on_submit>
                <input
                    type="text"
                    class="study-ask-input"
                    placeholder="Try “3 questions” or “unit 2 checkpoint”"
                    aria-label="What do you want to practise?"
                    prop:value=move || query.get()


                    on:input=move |ev| query.set(event_target_value(&ev))
                />
                <button type="submit" class="study-ask-btn" aria-label="Generate study item">
                    <Icon icon=icondata::LuArrowRight />
                </button>
            </form>

            {move || notice.get().map(|msg| view! {
                <p class="screen-notice" role="status">{msg}</p>
            })}

            <p class="section-eyebrow">"IN YOUR STUDY BOOK"</p>
            <div class="study-book-list">
                <a href="/study/flashcards" class="book-row">
                    <span class="study-tile-icon tint-orange"><Icon icon=icondata::LuCopy /></span>
                    <div class="book-copy">
                        <p class="book-title">"Lesson flashcards (FSRS)"</p>
                        <p class="book-sub">
                            {move || {
                                let c = catalog.get().active_course();
                                let completed = game_state.get().completed_lessons;
                                let done = c
                                    .units
                                    .iter()
                                    .flat_map(|u| u.lessons.iter())
                                    .filter(|l| completed.contains(&l.id))
                                    .count();
                                format!("{done} completed lesson topic(s) unlocked")
                            }}
                        </p>
                    </div>
                    <span class="pill-badge pill-orange" data-testid="study-due-badge">
                        {move || format!("{} due", due_count.get())}
                    </span>
                </a>

                {move || {
                    let c = catalog.get().active_course();
                    let completed = game_state.get().completed_lessons;
                    let unlocked: Vec<_> = c
                        .units
                        .iter()
                        .flat_map(|u| u.lessons.iter())
                        .filter(|l| completed.contains(&l.id))
                        .map(|l| (l.id.clone(), l.title.clone()))
                        .collect();
                    if unlocked.is_empty() {
                        view! {
                            <a href="/" class="book-row" data-testid="study-locked-hint">
                                <span class="study-tile-icon tint-neutral"><Icon icon=icondata::LuBookOpen /></span>
                                <div class="book-copy">
                                    <p class="book-title">"Finish your first lesson to unlock cards"</p>
                                    <p class="book-sub">"Each finished lesson adds its topic here automatically"</p>
                                </div>
                                <span class="pill-badge pill-neutral">"Path"</span>
                            </a>
                        }.into_any()
                    } else {
                        unlocked
                            .into_iter()
                            .map(|(lid, ltitle)| view! {
                                <a href=format!("/study/flashcards?topic={lid}") class="book-row" data-testid="study-unlocked-lesson">
                                    <span class="study-tile-icon tint-teal"><Icon icon=icondata::LuCheck /></span>
                                    <div class="book-copy">
                                        <p class="book-title">{ltitle}</p>
                                        <p class="book-sub">"Unlocked from completed lesson · tap to review"</p>
                                    </div>
                                    <span class="pill-badge pill-green">"Unlocked"</span>
                                </a>
                            })
                            .collect_view()
                            .into_any()
                    }
                }}

                <a href="/study/videos" class="book-row" data-testid="study-videos-link">
                    <span class="study-tile-icon tint-teal"><Icon icon=icondata::LuPlay /></span>
                    <div class="book-copy">
                        <p class="book-title">"Video clips (NewPipe / Piped)"</p>
                        <p class="book-sub">"Short timestamped snippets with notes"</p>
                    </div>
                    <span class="pill-badge pill-green">"Clips"</span>
                </a>


            </div>
        </div>
    }
}

#[derive(Clone, Copy)]
struct ResourceItem {
    title: &'static str,
    desc: &'static str,
    cost: &'static str,
    kind: &'static str,
    level: &'static str,
    #[allow(dead_code)]
    tone: &'static str,
    url: &'static str,
}

fn library_items_for_course(course_id: &str, title: &str) -> (&'static str, [ResourceItem; 4]) {
    let lower = format!("{} {}", course_id.to_lowercase(), title.to_lowercase());
    if lower.contains("japanese") || course_id == "jp-basics" {
        return (
            "Curated resources for Japanese, ranked for A1",
            [
                ResourceItem {
                    title: "Tae Kim's Guide to Japanese Grammar",
                    desc: "Clear grammar explanations for self-study beginners.",
                    cost: "FREE",
                    kind: "Website",
                    level: "A1-B1",
                    tone: "tint-teal",
                    url: "https://guidetojapanese.org/learn/",
                },
                ResourceItem {
                    title: "Genki I textbook + workbook",
                    desc: "Widely used university course; matches beginner units.",
                    cost: "PAID",
                    kind: "Books",
                    level: "A1-A2",
                    tone: "tint-amber",
                    url: "https://genki3.japantimes.co.jp/en/",
                },
                ResourceItem {
                    title: "WaniKani",
                    desc: "Kanji with mnemonics and spaced repetition reviews.",
                    cost: "PAID",
                    kind: "Apps",
                    level: "Kanji",
                    tone: "tint-purple",
                    url: "https://www.wanikani.com/",
                },
                ResourceItem {
                    title: "NHK News Web Easy",
                    desc: "Short real news articles in simple Japanese.",
                    cost: "FREE",
                    kind: "Video",
                    level: "A2-B1",
                    tone: "tint-coral",
                    url: "https://www3.nhk.or.jp/news/easy/",
                },
            ],
        );
    }
    if lower.contains("c++") || lower.contains("cpp") {
        return (
            "Curated resources for C++ (modern C++20/23)",
            [
                ResourceItem {
                    title: "cppreference.com",
                    desc: "Authoritative C++ standard library and language reference.",
                    cost: "FREE",
                    kind: "Website",
                    level: "All",
                    tone: "tint-teal",
                    url: "https://en.cppreference.com/",
                },
                ResourceItem {
                    title: "LearnCpp.com",
                    desc: "Structured free tutorial series covering modern C++ from zero.",
                    cost: "FREE",
                    kind: "Website",
                    level: "Beginner",
                    tone: "tint-coral",
                    url: "https://www.learncpp.com/",
                },
                ResourceItem {
                    title: "A Tour of C++ (3rd ed.)",
                    desc: "Concise overview of modern C++20 features by Bjarne Stroustrup.",
                    cost: "PAID",
                    kind: "Books",
                    level: "Core",
                    tone: "tint-amber",
                    url: "https://www.stroustrup.com/tour3.html",
                },
                ResourceItem {
                    title: "Compiler Explorer (Godbolt)",
                    desc: "Inspect generated assembly and compiler warnings live.",
                    cost: "FREE",
                    kind: "Apps",
                    level: "All",
                    tone: "tint-purple",
                    url: "https://godbolt.org/",
                },
            ],
        );
    }
    if lower.contains("rust") {
        return (
            "Curated resources for Rust programming",
            [
                ResourceItem {
                    title: "The Rust Programming Language",
                    desc: "Official free book covering ownership, traits, and async.",
                    cost: "FREE",
                    kind: "Books",
                    level: "Beginner",
                    tone: "tint-teal",
                    url: "https://doc.rust-lang.org/book/",
                },
                ResourceItem {
                    title: "Rust by Example",
                    desc: "Runnable annotated examples for every core concept.",
                    cost: "FREE",
                    kind: "Website",
                    level: "Core",
                    tone: "tint-coral",
                    url: "https://doc.rust-lang.org/rust-by-example/",
                },
                ResourceItem {
                    title: "Rustlings",
                    desc: "Small compiler-driven exercises you fix locally.",
                    cost: "FREE",
                    kind: "Apps",
                    level: "Practice",
                    tone: "tint-purple",
                    url: "https://github.com/rust-lang/rustlings",
                },
                ResourceItem {
                    title: "Programming Rust",
                    desc: "Deep systems guide to memory layout, lifetimes, and concurrency.",
                    cost: "PAID",
                    kind: "Books",
                    level: "Deep",
                    tone: "tint-amber",
                    url: "https://www.oreilly.com/library/view/programming-rust-2nd/9781492052586/",
                },
            ],
        );
    }
    if lower.contains("wireshark") || lower.contains("cyber") || lower.contains("network") {
        return (
            "Curated resources for networking & defensive cyber",
            [
                ResourceItem {
                    title: "Wireshark User's Guide",
                    desc: "Official display-filter syntax and capture docs.",
                    cost: "FREE",
                    kind: "Website",
                    level: "Core",
                    tone: "tint-teal",
                    url: "https://www.wireshark.org/docs/wsug_html_chunked/",
                },
                ResourceItem {
                    title: "OWASP Cheat Sheet Series",
                    desc: "Practical web security and defensive coding references.",
                    cost: "FREE",
                    kind: "Website",
                    level: "All",
                    tone: "tint-coral",
                    url: "https://cheatsheetseries.owasp.org/",
                },
                ResourceItem {
                    title: "MITRE ATT&CK",
                    desc: "Knowledge base of adversary tactics and mitigations.",
                    cost: "FREE",
                    kind: "Website",
                    level: "Applied",
                    tone: "tint-purple",
                    url: "https://attack.mitre.org/",
                },
                ResourceItem {
                    title: "Practical Packet Analysis",
                    desc: "Hands-on packet troubleshooting with real pcap examples.",
                    cost: "PAID",
                    kind: "Books",
                    level: "Core",
                    tone: "tint-amber",
                    url: "https://nostarch.com/packetanalysis3",
                },
            ],
        );
    }
    (
        "Curated open textbooks & interactive references",
        [
            ResourceItem {
                title: "OpenStax Textbooks",
                desc: "Peer-reviewed free textbooks across math, physics, and CS.",
                cost: "FREE",
                kind: "Books",
                level: "All",
                tone: "tint-teal",
                url: "https://openstax.org/",
            },
            ResourceItem {
                title: "MIT OpenCourseWare",
                desc: "Free university lecture notes, videos, and problem sets.",
                cost: "FREE",
                kind: "Video",
                level: "All",
                tone: "tint-coral",
                url: "https://ocw.mit.edu/",
            },
            ResourceItem {
                title: "Brilliant",
                desc: "Visual interactive problem solving for math and science.",
                cost: "PAID",
                kind: "Apps",
                level: "Visual",
                tone: "tint-purple",
                url: "https://brilliant.org/",
            },
            ResourceItem {
                title: "Khan Academy",
                desc: "Free worked examples and mastery practice tracks.",
                cost: "FREE",
                kind: "Website",
                level: "Beginner",
                tone: "tint-amber",
                url: "https://www.khanacademy.org/",
            },
        ],
    )
}

#[component]
pub fn LibraryPage() -> impl IntoView {
    let catalog = use_course_catalog();
    let filter = RwSignal::new("All");
    let searching = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let discover = move |_| {
        let course = catalog.get_untracked().active_course();
        let id = course.id;
        let before = course.library_items.len();
        let url = resolve_api_url(&format!("/api/courses/{id}/materials"));
        searching.set(true);
        status.set("Looking for books, courses and practice materials…".into());
        let cb = Closure::once(move |ok: bool, code: u16, body: String| {
            if ok && let Ok(items) = serde_json::from_str::<Vec<CourseLibraryItem>>(&body) {
                let added = items.len().saturating_sub(before);
                catalog.update(|cat| {
                    if let Some(c) = cat.courses.iter_mut().find(|c| c.id == id) {
                        c.library_items = items;
                    }
                });
                if !status.is_disposed() {
                    filter.set("All");
                    status.set(if added == 0 {
                        "No new matches this time. Try again later.".into()
                    } else {
                        format!("Added {added} more resources.")
                    });
                }
            } else if !status.is_disposed() {
                status.set(if code == 409 {
                    "This course is updating. Try again when it finishes.".into()
                } else {
                    "Search unavailable. Your saved library is unchanged.".into()
                });
            }
            if !searching.is_disposed() {
                searching.set(false);
            }
        });
        lore_fetch_json(&url, "POST", "{}", 55000, &cb);
        cb.forget();
    };
    let filters = [
        "All",
        "Free",
        "Paid",
        "Books",
        "Courses",
        "Practice",
        "Video",
        "Apps",
        "Website",
        "Check access",
    ];

    view! {
        <div class="screen">
            <h1 class="screen-title">"Library"</h1>
            <p class="screen-sub">
                {move || {
                    let c = catalog.get().active_course();
                    format!("{} · Books, courses and practice materials",c.title)
                }}
            </p>

            <button type="button" class="btn btn-ghost" data-testid="more-materials" disabled=move ||searching.get() on:click=discover>"Find more materials"</button>
            <p class="screen-sub" role="status">{move || status.get()}</p>
            <div class="chip-row">
                {filters
                    .into_iter()
                    .map(|f| {
                        let is_active = move || filter.get() == f;
                        view! {
                            <button
                                type="button"
                                aria-pressed=move || is_active().to_string()
                                class=move || if is_active() { "chip chip-selected" } else { "chip" }
                                on:click=move |_| filter.set(f)
                            >
                                {f}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            <div class="library-list">
                {move || {
                    let active = filter.get();
                    let c = catalog.get().active_course();
                    let items: Vec<CourseLibraryItem> = if !c.library_items.is_empty() {
                        c.library_items.clone()
                    } else {
                        let (_, seeded) = library_items_for_course(&c.id, &c.title);
                        seeded
                            .into_iter()
                            .map(|it| CourseLibraryItem {
                                title: it.title.into(),
                                desc: it.desc.into(),
                                cost: it.cost.into(),
                                kind: it.kind.into(),
                                level: it.level.into(),
                                url: it.url.into(),
                            })
                            .collect()
                    };
                    items
                        .into_iter()
                        .filter(|item| {
                            active == "All"
                                || (active == "Free" && item.cost == "FREE")
                                || (active == "Paid" && item.cost == "PAID")
                                || (active == "Check access" && item.cost != "PAID" && item.cost != "FREE")
                                || item.kind == active
                        })
                        .enumerate()
                        .map(|(idx, item)| {
                            let icon = match item.kind.as_str() {
                                "Books" => view! { <Icon icon=icondata::LuBookOpen /> }.into_any(),
                                "Apps" => view! { <Icon icon=icondata::LuSmartphone /> }.into_any(),
                                "Video" => view! { <Icon icon=icondata::LuPlay /> }.into_any(),
                                _ => view! { <Icon icon=icondata::LuGlobe /> }.into_any(),
                            };
                            let tone = match idx % 4 {
                                0 => "tint-teal",
                                1 => "tint-amber",
                                2 => "tint-purple",
                                _ => "tint-coral",
                            };
                            let cost_cls = if item.cost == "FREE" {
                                "pill-badge pill-green"
                            } else {
                                "pill-badge pill-amber"
                            };
                            view! {
                                <a
                                    href=item.url
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    class="lib-card"
                                >
                                    <span class=format!("study-tile-icon {tone}")>{icon}</span>
                                    <div class="lib-copy">
                                        <p class="lib-title">{item.title}</p>
                                        <p class="lib-desc">{item.desc}</p>
                                        <div class="lib-tags">
                                            <span class=cost_cls>{item.cost}</span>
                                            <span class="pill-badge pill-neutral">{item.kind}</span>
                                            <span class="pill-badge pill-neutral">{item.level}</span>
                                        </div>
                                    </div>
                                </a>
                            }
                        })
                        .collect_view()
                }}
            </div>
        </div>
    }
}

#[component]
pub fn PipTutorPage() -> impl IntoView {
    let catalog = use_course_catalog();
    let game_state = use_game_state();
    let pip_state = RwSignal::new(PipState::Idle);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    let prompt_input = RwSignal::new(String::new());
    let active_reply = RwSignal::new(None::<PipTutorReply>);
    let error_msg = RwSignal::new(None::<String>);
    let sending = RwSignal::new(false);
    let history = RwSignal::new(Vec::<(String, String)>::new());
    let history_key =
        Memo::new(move |_| format!("lore.pip.v1.{}", catalog.get().active_course().id));
    Effect::new(move |_| {
        history.set(
            crate::state::lore_storage_get(&history_key.get())
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default(),
        );
        active_reply.set(None);
        error_msg.set(None);
    });

    let ask_pip = move |raw: String, want_diagram: bool| {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() || sending.get_untracked() {
            return;
        }
        prompt_input.set(String::new());
        sending.set(true);
        active_reply.set(None);
        error_msg.set(None);
        pip_state.set(PipState::Thinking);

        let course = catalog.get_untracked().active_course();
        let key = history_key.get_untracked();
        let current_context = course
            .units
            .iter()
            .find(|u| {
                u.lessons
                    .iter()
                    .any(|l| !game_state.get_untracked().completed_lessons.contains(&l.id))
            })
            .map(|u| {
                format!(
                    "Level: {}. Current unit: {}. {}",
                    course.level, u.title, u.summary
                )
            });
        let course_title = course.title;
        let completed_lessons: Vec<String> = game_state
            .get_untracked()
            .completed_lessons
            .iter()
            .cloned()
            .collect();
        let req = PipTutorRequest {
            message: trimmed.clone(),
            course_title,
            current_context,
            completed_lessons,
            want_diagram,
            history: history.get_untracked(),
            is_active_quiz: false,
        };
        let payload = serde_json::to_string(&req).unwrap_or_default();
        let url = resolve_api_url("/api/ai/tutor");
        let user_msg = trimmed;

        let cb = Closure::once(move |ok: bool, status: u16, body: String| {
            sending.set(false);
            if ok && let Ok(reply) = serde_json::from_str::<PipTutorReply>(&body) {
                // Save first. The learner may have left this screen or course while
                // the model was thinking, and the reply should still be there.
                let mut saved: Vec<(String, String)> = crate::state::lore_storage_get(&key)
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                saved.push((user_msg, reply.explanation.clone()));
                let extra = saved.len().saturating_sub(8);
                saved.drain(..extra);
                if let Ok(json) = serde_json::to_string(&saved) {
                    crate::state::lore_storage_set(&key, &json);
                }
                if history_key.try_get_untracked().as_ref() != Some(&key) {
                    return;
                }
                history.set(saved);
                if reply.refused_direct_answer {
                    pip_trigger.set(Some(PipTrigger::Wrong));
                    pip_state.set(PipState::Idle);
                } else {
                    pip_state.set(PipState::Talking);
                }
                active_reply.set(Some(reply));
            } else {
                pip_trigger.set(Some(PipTrigger::Wrong));
                pip_state.set(PipState::Idle);
                if prompt_input
                    .try_get_untracked()
                    .is_some_and(|s| s.is_empty())
                {
                    prompt_input.set(user_msg);
                }
                error_msg.set(Some(extract_api_error(status, &body)));
            }
        });
        lore_fetch_json(&url, "POST", &payload, 365_000, &cb);
        cb.forget();
    };

    let prompts = [
        (
            "Explain my current unit",
            "Explain the core idea of my current course simply, with a concrete example.",
        ),
        (
            "Make a diagram",
            "Create a visual diagram explaining the main concept I'm learning right now.",
        ),
        (
            "Give me a quick quiz question",
            "Ask me one good practice question on what I'm studying to check my understanding.",
        ),
    ];

    view! {
        <div class="screen pip-tutor">
            <h1 class="screen-title">"Pip"</h1>
            <p class="screen-sub">"Live AI tutor & visual explainers — ask anything"</p>

            <div class="pip-tutor-stage">
                <Pip state=pip_state.read_only() trigger=pip_trigger />
                <div class="pip-tutor-bubble">
                    <p>
                        {move || {
                            if sending.get() {
                                "Thinking...".to_string()
                            } else {
                                active_reply
                                    .get()
                                    .map(|r| r.headline)
                                    .unwrap_or_else(|| "Ask me anything — history, Russian, Japanese, code, science, or a diagram.".to_string())
                            }
                        }}
                    </p>
                </div>
            </div>

            <div class="pip-drawer-compose">
                <input
                    type="text"
                    class="ta-input"
                    data-testid="pip-tab-input"
                    placeholder="Ask Pip anything..."
                    aria-label="Your question for Pip"
                    prop:value=move || prompt_input.get()
                    on:input=move |ev| prompt_input.set(event_target_value(&ev))
                    on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                        if ev.key() == "Enter" {
                            ev.prevent_default();
                            ask_pip(prompt_input.get_untracked(), false);
                        }
                    }
                />
                <button
                    type="button"
                    class="btn btn-amber pip-send-btn"
                    data-testid="pip-tab-send"
                    disabled=move || sending.get()
                    on:click=move |_| ask_pip(prompt_input.get_untracked(), false)
                >
                    {move || if sending.get() { "..." } else { "ASK" }}
                </button>
            </div>

            <div class="lab-term-chips" aria-label="Quick prompts">
                {prompts
                    .into_iter()
                    .map(|(label, query)| {
                        let want_d = label == "Make a diagram";
                        view! {
                            <button
                                type="button"
                                class="chip"
                                on:click=move |_| ask_pip(query.to_string(), want_d)
                            >
                                {label}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            {move || error_msg.get().map(|err| view! {
                <div class="practical-feedback practical-feedback-warn" data-testid="pip-tab-error">
                    <p class="lab-title">"Pip couldn't reach your AI provider"</p>
                    <p>{err}</p>
                    <a href="/settings/ai" class="btn btn-ghost">"Open AI Settings"</a>
                </div>
            })}

            {move || (!history.get().is_empty()).then(||view!{
                <details class="pip-msg-bot">
                    <summary>"Recent questions on this device"</summary>
                    {move || history.get().into_iter().rev().map(|(q,a)|view!{<strong>{q}</strong><p style="white-space:pre-wrap">{a}</p>}).collect_view()}
                    <button class="btn btn-ghost" on:click=move |_| {
                        crate::state::lore_storage_set(&history_key.get_untracked(),"[]");
                        history.set(vec![]);active_reply.set(None);
                    }>"Clear conversation"</button>
                </details>
            })}
            {move || active_reply.get().map(|r| view! {
                <div class="pip-msg-bot" data-testid="pip-tab-reply">
                    <div class="pip-msg-bot-head">
                        <span class="lab-title">{r.headline}</span>
                        {r.refused_direct_answer.then(|| view! {
                            <span class="pill-badge pill-coral pip-refusal-badge" data-testid="pip-tab-refusal">
                                "No direct answers"
                            </span>
                        })}
                    </div>
                    <p class="pip-msg-body" style="white-space:pre-wrap;overflow-wrap:anywhere">{r.explanation}</p>
                    <p class="pip-msg-ground">{r.guardrail_notice}</p>
                    {r.diagram.map(|d| view! {
                        <VisualDiagramView diagram=d />
                    })}
                    <div class="pip-msg-question">
                        <span class="onboard-label">"THINK ABOUT IT"</span>
                        <p>{r.guiding_question}</p>
                    </div>
                </div>
            })}
        </div>
    }
}

#[component]
pub fn MePage() -> impl IntoView {
    let game_state = use_game_state();
    let catalog = use_course_catalog();
    let toast = RwSignal::new(None::<String>);
    let checkin_note = RwSignal::new(String::new());

    let log_checkin = move |status: CheckInStatus, label: &'static str| {
        let cid = catalog.get_untracked().active_course_id;
        let note = checkin_note.get_untracked();
        let mins = match status {
            CheckInStatus::Completed => 60,
            CheckInStatus::Partial => 25,
            CheckInStatus::Rescheduled => 0,
        };
        game_state.update(|gs| gs.record_check_in(&cid, status, mins, note, now_unix_secs()));
        checkin_note.set(String::new());
        toast.set(Some(format!("Check-in logged: {label}")));
    };

    view! {
        <div class="screen">
            <h1 class="screen-title">"Me"</h1>
            <p class="screen-sub">"Progress & daily goals (Europe/London)"</p>
            <p class="screen-sub" data-testid="sync-status" role="status">"Checking saved progress…"</p>

            {move || toast.get().map(|msg| view! {
                <div class="path-toast" role="status">{msg}</div>
            })}

            <div class="complete-tiles">
                <div class="stat-tile stat-tile-amber">
                    <span class="stat-tile-head">"STREAK"</span>
                    <span class="stat-tile-body">{move || game_state.get().streak}</span>
                </div>
                <div class="stat-tile stat-tile-green">
                    <span class="stat-tile-head">"TOTAL XP"</span>
                    <span class="stat-tile-body">{move || game_state.get().xp}</span>
                </div>
                <div class="stat-tile stat-tile-teal">
                    <span class="stat-tile-head">"STREAK SAVES"</span>
                    <span class="stat-tile-body" data-testid="me-streak-saves">
                        {move || format!("⚡ {}/5", game_state.get().streak_freezes)}
                    </span>
                </div>
            </div>

            <div class="me-goal-card">
                <div class="me-goal-head">
                    <span class="me-goal-title">"Daily XP goal"</span>
                    <span class="me-goal-val">
                        {move || {
                            let gs = game_state.get();
                            format!("{} / {} XP", gs.daily_xp, gs.daily_goal_xp)
                        }}
                    </span>
                </div>
                <div class="progress">
                    <div
                        class="progress-fill"
                        style=move || {
                            let gs = game_state.get();
                            let pct = if gs.daily_goal_xp > 0 {
                                ((gs.daily_xp as f64 / gs.daily_goal_xp as f64) * 100.0)
                                    .min(100.0)
                                    .round() as u32
                            } else {
                                0
                            };
                            format!("width: {pct}%")
                        }
                    ></div>
                </div>
            </div>

            <div class="me-goal-card" data-testid="study-checkin-card">
                <div class="me-goal-head">
                    <span class="me-goal-title">"Session check-in"</span>
                    <span class="screen-sub">"Retention & participation"</span>
                </div>
                <p class="onboard-note">"How did your scheduled study session go today?"</p>
                <input
                    type="text"
                    class="ta-input"
                    data-testid="checkin-note"
                    placeholder="Optional note (e.g. finished ownership lab)"
                    aria-label="Note for this session"
                    prop:value=move || checkin_note.get()
                    on:input=move |ev| checkin_note.set(event_target_value(&ev))
                />
                <div class="onboard-grid-3">
                    <button
                        type="button"
                        class="onboard-choice onboard-choice-active"
                        data-testid="checkin-completed"
                        on:click=move |_| log_checkin(CheckInStatus::Completed, "Completed")
                    >
                        "Completed"
                    </button>
                    <button
                        type="button"
                        class="onboard-choice"
                        on:click=move |_| log_checkin(CheckInStatus::Partial, "Partial")
                    >
                        "Partial"
                    </button>
                    <button
                        type="button"
                        class="onboard-choice"
                        on:click=move |_| log_checkin(CheckInStatus::Rescheduled, "Rescheduled")
                    >
                        "Reschedule"
                    </button>
                </div>
                {move || game_state.get().check_ins.last().map(|entry| view! {
                    <p class="onboard-note" data-testid="checkin-status">
                        {format!("Last check-in: {:?} ({}){}", entry.status, entry.day, if entry.note.is_empty() { String::new() } else { format!(" — {}", entry.note) })}
                    </p>
                })}
            </div>

            <p class="section-eyebrow">"DAILY QUESTS"</p>
            <div class="quest-list">
                {move || {
                    let quests = game_state.get().daily_quests;
                    quests
                        .into_iter()
                        .map(|q| {
                            let qid = q.id.clone();
                            let done = q.is_complete();
                            let claimed = q.claimed;
                            let pct = if q.target > 0 {
                                ((q.progress as f64 / q.target as f64) * 100.0)
                                    .min(100.0)
                                    .round() as u32
                            } else {
                                0
                            };
                            view! {
                                <div class="quest-card">
                                    <div class="quest-copy">
                                        <p class="quest-title">{q.title}</p>
                                        <div class="progress">
                                            <div
                                                class="progress-fill"
                                                style=format!("width: {pct}%")
                                            ></div>
                                        </div>
                                        <span class="quest-meta">
                                            {format!("{} / {} · keeps your streak rolling", q.progress, q.target)}
                                        </span>
                                    </div>
                                    <button
                                        type="button"
                                        class=if done && !claimed {
                                            "btn btn-teal quest-btn"
                                        } else {
                                            "btn btn-ghost quest-btn"
                                        }
                                        disabled=!(done && !claimed)
                                        on:click=move |_| {
                                            let mut awarded = 0;
                                            game_state.update(|gs| {
                                                awarded = gs.claim_quest(&qid);
                                            });
                                            if awarded > 0 {
                                                toast.set(Some("Daily quest completed!".into()));
                                            }
                                        }
                                    >
                                        {if claimed {
                                            "DONE"
                                        } else if done {
                                            "CLAIM"
                                        } else {
                                            "IN PLAY"
                                        }}
                                    </button>
                                </div>
                            }
                        })
                        .collect_view()
                }}
            </div>

            <p class="section-eyebrow">"COURSES"</p>
            <div class="me-course-card">
                <div class="me-goal-head">
                    <span class="me-goal-title">
                        {move || use_course_catalog().get().active_course().title}
                    </span>
                    <span class="pill-badge pill-green">
                        {move || {
                            let n = use_course_catalog().get().courses.len();
                            if n == 1 {
                                "1 course".to_string()
                            } else {
                                format!("{n} courses")
                            }
                        }}
                    </span>
                </div>
                <a href="/new-course" class="btn btn-teal me-new-course-btn" data-testid="me-new-course">
                    "+ Request a new course"
                </a>
            </div>

            <p class="section-eyebrow">"SETTINGS"</p>
            <div class="me-goal-card">
                <div class="me-goal-head">
                    <span class="me-goal-title">"Appearance"</span>
                </div>
                <div class="onboard-grid-3">
                    {let theme = use_theme();
                    [("light", "Light"), ("dark", "Dark"), ("system", "System")]
                        .into_iter()
                        .map(|(val, label)| {
                            let is_active = move || theme.get() == val;
                            view! {
                                <button
                                    type="button"
                                    data-testid=format!("theme-{val}")
                                    aria-pressed=move || is_active().to_string()
                                    class=move || {
                                        if is_active() {
                                            "onboard-choice onboard-choice-active"
                                        } else {
                                            "onboard-choice"
                                        }
                                    }
                                    on:click=move |_| theme.set(val.to_string())
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
                <a href="/settings/ai" class="btn btn-ghost me-new-course-btn" data-testid="me-ai-settings">
                    "AI providers (Local · Claude · ChatGPT · Gemini · Antigravity)"
                </a>
                <a href="/settings/storage" class="btn btn-ghost me-new-course-btn" data-testid="me-storage-settings">
                    "Cloud storage & video (Nextcloud · Drive · OneDrive)"
                </a>
            </div>

            <p class="screen-sub">
                "An AI model writes most lessons and feedback and can be wrong. Check anything that matters, such as health, law, money or safety, with a qualified person."
            </p>
            <div class="me-meta-row">
                <a href="/labs" class="me-gallery-link">"Open code, speech & cyber labs"</a>
                " · "
                <a href="/gallery" class="me-gallery-link">"Component gallery (dev)"</a>
                " · "
                <a href="/licenses/THIRD_PARTY_LICENSES.txt" target="_blank" class="me-gallery-link">"Open-source licenses"</a>
            </div>
        </div>
    }
}
