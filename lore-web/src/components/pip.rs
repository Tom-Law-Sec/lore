//! Pip — the Lore raven mascot (plan §4.3 / §5, source of truth
//! `docs/reference/pip-states.html`).
//!
//! One component, inline SVG viewBox `0 0 104 104`, CSS keyframes copied
//! **exactly** from the reference (see `styles/pip.css`). Eight states:
//! Idle, Listening, Reading, Thinking, Advising (`st-talking`), Correct,
//! Wrong, Lesson complete (`st-complete`).
//!
//! API: a `state` input (the ambient state) plus `correct` / `wrong` /
//! `celebrate` triggers. A trigger plays its animation **once** (`.pip-once`
//! sets `animation-iteration-count: 1`) and then clears itself, so Pip returns
//! to the last ambient state. Reduced motion: `.pip *{animation:none}` keeps
//! the still poses / faces (plan §5, §14).

use leptos::prelude::*;
use std::time::Duration;

/// The eight Pip states. Class map per plan §5: `st-idle`, `st-listening`,
/// `st-reading`, `st-thinking`, `st-talking` (Advising), `st-correct`,
/// `st-wrong`, `st-complete`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PipState {
    #[default]
    Idle,
    Listening,
    Reading,
    Thinking,
    Talking,
    Correct,
    Wrong,
    Complete,
    /// Spyglass line-by-line code inspector animation (deliberately excluded
    /// from `PipState::ALL` so the 8-state `/gallery` reference baselines stay untouched).
    Inspecting,
}

impl PipState {
    pub const ALL: [PipState; 8] = [
        PipState::Idle,
        PipState::Listening,
        PipState::Reading,
        PipState::Thinking,
        PipState::Talking,
        PipState::Correct,
        PipState::Wrong,
        PipState::Complete,
    ];

    /// CSS state class (plan §5 state class map).
    pub const fn class(self) -> &'static str {
        match self {
            PipState::Idle => "st-idle",
            PipState::Listening => "st-listening",
            PipState::Reading => "st-reading",
            PipState::Thinking => "st-thinking",
            PipState::Talking => "st-talking",
            PipState::Correct => "st-correct",
            PipState::Wrong => "st-wrong",
            PipState::Complete => "st-complete",
            PipState::Inspecting => "st-inspecting",
        }
    }

    /// aria-label suffix, matching pip-states.html.
    pub const fn label(self) -> &'static str {
        match self {
            PipState::Idle => "idle",
            PipState::Listening => "listening",
            PipState::Reading => "reading",
            PipState::Thinking => "thinking",
            PipState::Talking => "advising",
            PipState::Correct => "correct",
            PipState::Wrong => "wrong",
            PipState::Complete => "lesson complete",
            PipState::Inspecting => "inspecting code with spyglass",
        }
    }

    /// Display title (gallery card heading).
    pub const fn title(self) -> &'static str {
        match self {
            PipState::Idle => "Idle",
            PipState::Listening => "Listening",
            PipState::Reading => "Reading",
            PipState::Thinking => "Thinking",
            PipState::Talking => "Advising",
            PipState::Correct => "Correct",
            PipState::Wrong => "Wrong",
            PipState::Complete => "Lesson complete",
            PipState::Inspecting => "Inspecting",
        }
    }
}

/// One-shot triggers (plan §4.3): `correct` / `wrong` / `celebrate` play once,
/// then return to the last `state`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PipTrigger {
    Correct,
    Wrong,
    Celebrate,
}

impl PipTrigger {
    /// The state this trigger plays.
    pub const fn state(self) -> PipState {
        match self {
            PipTrigger::Correct => PipState::Correct,
            PipTrigger::Wrong => PipState::Wrong,
            PipTrigger::Celebrate => PipState::Complete,
        }
    }

    /// How long the one-shot plays before returning (the primary animation's
    /// duration from pip-states.html: hop 1.6s, shake 2.4s, hop 1.1s).
    pub const fn duration_ms(self) -> u64 {
        match self {
            PipTrigger::Correct => 1600,
            PipTrigger::Wrong => 2400,
            PipTrigger::Celebrate => 1100,
        }
    }
}

/// Wings (Lesson complete only), drawn behind the body.
fn pip_wings(state: PipState) -> AnyView {
    match state {
        PipState::Complete => view! {
            <path
                class="wl"
                d="M44 62C34 46 20 32 4 26c6 6 8 10 8 14-4-2-8-2-10 0 8 4 12 10 14 18 8 8 20 8 28 4z"
                fill="#3F3880"
            />
            <path
                class="wr"
                d="M62 62c6-14 14-26 26-32-4 6-5 10-5 14 4-2 7-2 9 0-6 4-9 10-11 18-6 6-13 6-19 2z"
                fill="#3F3880"
            />
        }
        .into_any(),
        _ => ().into_any(),
    }
}

/// Body. Lesson complete drops the wing detail + feather marks (wings replace
/// them); every other state keeps the full body.
fn pip_body(state: PipState) -> AnyView {
    match state {
        PipState::Complete => view! {
            <g class="body">
                <path
                    d="M28 84C18 66 24 46 44 42c18-3 32 8 33 24 1 16-10 26-27 26-8 0-16-3-22-8z"
                    fill="#2E2A5A"
                />
            </g>
        }
        .into_any(),
        _ => view! {
            <g class="body">
                <path
                    d="M28 84C18 66 24 46 44 42c18-3 32 8 33 24 1 16-10 26-27 26-8 0-16-3-22-8z"
                    fill="#2E2A5A"
                />
                <path
                    d="M38 54c14-4 30 3 34 18-8-4-18-3-27 4-4 2-8 6-11 10-5-10-4-24 4-32z"
                    fill="#3F3880"
                />
                <path d="M44 74l8-5M42 80l8-5" stroke="#221E46" stroke-width="2" stroke-linecap="round" />
            </g>
        }
        .into_any(),
    }
}

/// Head. Correct/Complete swap the eye for a happy arc; Wrong droops the brow.
fn pip_head(state: PipState) -> AnyView {
    let eye = match state {
        PipState::Correct | PipState::Complete => view! {
            <path
                d="M62 31q5-6 10 0"
                stroke="#FFFFFF"
                stroke-width="3"
                stroke-linecap="round"
                fill="none"
            />
        }
        .into_any(),
        _ => view! {
            <g class="eye">
                <circle cx="67" cy="29" r="6" fill="#FFFFFF" />
                <g class="pupil">
                    <circle cx="68" cy="29" r="3.8" fill="#14B8A6" />
                    <circle cx="68.4" cy="29" r="1.9" fill="#0B0A1A" />
                    <circle cx="69.6" cy="27.6" r="1" fill="#FFFFFF" />
                </g>
            </g>
        }
        .into_any(),
    };
    let brow = match state {
        PipState::Wrong => view! {
            <path
                d="M58 21c4-1 10 1 14 5"
                stroke="#221E46"
                stroke-width="2.4"
                stroke-linecap="round"
                fill="none"
            />
        }
        .into_any(),
        _ => view! {
            <path
                d="M58 22c4-3 10-3 14 1"
                stroke="#221E46"
                stroke-width="2.4"
                stroke-linecap="round"
                fill="none"
            />
        }
        .into_any(),
    };
    view! {
        <g class="head">
            <path d="M44 20l-6-8 10 4z" fill="#2E2A5A" />
            <circle cx="60" cy="32" r="19" fill="#2E2A5A" />
            <path d="M76 26l22 9H76z" fill="#F5A524" />
            <path class="jaw" d="M76 35h22l-22 7z" fill="#D9861A" />
            {eye}
            {brow}
        </g>
    }
    .into_any()
}

/// State extras drawn after the head: Listening waves, Reading page, Thinking
/// dots, Correct spark.
fn pip_extras(state: PipState) -> AnyView {
    match state {
        PipState::Listening => view! {
            <g class="waves" fill="none" stroke="#14B8A6" stroke-width="2.4" stroke-linecap="round">
                <path class="w1" d="M84 14q4 5 0 10" />
                <path class="w2" d="M89 10q7 9 0 18" />
            </g>
        }
        .into_any(),
        PipState::Reading => view! {
            <g class="page">
                <rect
                    x="80"
                    y="48"
                    width="18"
                    height="22"
                    rx="2"
                    fill="#FFFFFF"
                    stroke="#C4C8D4"
                    stroke-width="1.6"
                />
                <path
                    d="M84 54h10M84 59h10M84 64h6"
                    stroke="#C4C8D4"
                    stroke-width="1.6"
                    stroke-linecap="round"
                />
            </g>
        }
        .into_any(),
        PipState::Thinking => view! {
            <g fill="#14B8A6">
                <circle class="d1" cx="74" cy="6" r="3" />
                <circle class="d2" cx="83" cy="6" r="3" />
                <circle class="d3" cx="92" cy="6" r="3" />
            </g>
        }
        .into_any(),
        PipState::Correct => view! {
            <path class="spark" d="M88 10l2 5 5 2-5 2-2 5-2-5-5-2 5-2z" fill="#F5A524" />
        }
        .into_any(),
        PipState::Inspecting => view! {
            <g class="spyglass">
                <line
                    x1="78"
                    y1="52"
                    x2="72"
                    y2="68"
                    stroke="#D9861A"
                    stroke-width="3.6"
                    stroke-linecap="round"
                />
                <circle
                    cx="85"
                    cy="41"
                    r="11"
                    fill="rgba(20, 184, 166, 0.28)"
                    stroke="#F5A524"
                    stroke-width="3.2"
                />
                <circle
                    cx="85"
                    cy="41"
                    r="9.4"
                    fill="none"
                    stroke="#B86E08"
                    stroke-width="1"
                    opacity="0.55"
                />
                <path
                    d="M80 37a6 6 0 0 1 6-3"
                    fill="none"
                    stroke="#FFFFFF"
                    stroke-width="2"
                    stroke-linecap="round"
                    opacity="0.88"
                />
                <path
                    class="spark"
                    d="M95 29l1.4 3.2 3.2 1.4-3.2 1.4-1.4 3.2-1.4-3.2-3.2-1.4 3.2-1.4z"
                    fill="#14B8A6"
                />
            </g>
        }
        .into_any(),
        _ => ().into_any(),
    }
}

/// The full `<g class="whole">` for a state: tail, legs, wings, body, head,
/// extras (order matches pip-states.html). Only `PipState::Inspecting` splits
/// the legs into `.leg-left`/`.leg-right` so the 8 baseline states stay untouched.
fn pip_whole(state: PipState) -> AnyView {
    let legs = if state == PipState::Inspecting {
        view! {
            <g class="leg-left">
                <path
                    d="M44 86v12M40 98h8"
                    stroke="#F5A524"
                    stroke-width="2.6"
                    stroke-linecap="round"
                    fill="none"
                />
            </g>
            <g class="leg-right">
                <path
                    d="M54 86v12M50 98h8"
                    stroke="#F5A524"
                    stroke-width="2.6"
                    stroke-linecap="round"
                    fill="none"
                />
            </g>
        }
        .into_any()
    } else {
        view! {
            <path
                d="M44 86v12M54 86v12M40 98h8M50 98h8"
                stroke="#F5A524"
                stroke-width="2.6"
                stroke-linecap="round"
                fill="none"
            />
        }
        .into_any()
    };
    view! {
        <g class="whole">
            <path d="M30 78L8 92l6-11-9 1 20-14z" fill="#221E46" />
            {legs}
            {pip_wings(state)}
            {pip_body(state)}
            {pip_head(state)}
            {pip_extras(state)}
        </g>
    }
    .into_any()
}

/// Pip the raven. `state` is the ambient state; `trigger` fires a one-shot
/// (correct/wrong/celebrate) that plays once and then clears, returning Pip to
/// `state`.
#[component]
pub fn Pip(state: ReadSignal<PipState>, trigger: RwSignal<Option<PipTrigger>>) -> impl IntoView {
    // Play-once: when a trigger is set, schedule its clear after the one-shot
    // duration. The guard only clears if the trigger is still the same one, so
    // a re-trigger isn't cut short by the previous timeout.
    Effect::new(move |_| {
        if let Some(t) = trigger.get() {
            let ms = t.duration_ms();
            set_timeout(
                move || {
                    if trigger.try_get_untracked().flatten() == Some(t) {
                        trigger.set(None);
                    }
                },
                Duration::from_millis(ms),
            );
        }
    });

    let display = move || match trigger.get() {
        Some(t) => t.state(),
        None => state.get(),
    };

    view! {
        <svg
            class=move || {
                let mut c = format!("pip {}", display().class());
                if trigger.get().is_some() {
                    c.push_str(" pip-once");
                }
                c
            }
            width="120"
            height="120"
            viewBox=move || if display()==PipState::Inspecting {"-12 -12 140 132"}else{"0 0 104 104"}
            role="img"
            aria-label=move || format!("Pip the raven, {}", display().label())
        >
            <ellipse class="shadow" cx="50" cy="99" rx="22" ry="3" fill="#2B2D42" opacity=".10" />
            {move || pip_whole(display())}
        </svg>
    }
}

/// Companion animated code-inspection stage: Pip walks/scans with a brass
/// spyglass beside a live numbered preview of the code while a glowing teal
/// scan beam sweeps line-by-line during AI/compiler inspection.
#[component]
pub fn PipCodeInspector(
    active: Signal<bool>,
    filename: Signal<String>,
    lines: Signal<Vec<String>>,
    status_text: Signal<String>,
) -> impl IntoView {
    let stage = NodeRef::<leptos::html::Div>::new();
    let pip_state = RwSignal::new(PipState::Idle);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    Effect::new(move |_| {
        pip_state.set(if active.get() {
            if let Some(element) = stage.get() {
                element.scroll_into_view();
            }
            PipState::Inspecting
        } else {
            PipState::Idle
        });
    });

    view! {
        <div node_ref=stage
            class=move || {
                if active.get() {
                    "pip-inspector-stage pip-inspector-active"
                } else {
                    "pip-inspector-stage"
                }
            }
            data-testid="pip-code-inspector"
            data-inspecting=move || if active.get() { "true" } else { "false" }
        >
            <div class="pip-inspector-avatar">
                <Pip state=pip_state.read_only() trigger=pip_trigger />
                <span class="pip-inspector-track" aria-hidden="true"></span>
            </div>
            <div class="pip-inspector-code">
                <div class="pip-inspector-head">
                    <span class="pip-inspector-file">{move || filename.get()}</span>
                    <span class=move || {
                        if active.get() {
                            "pip-inspector-pill pip-inspector-pill-live"
                        } else {
                            "pip-inspector-pill"
                        }
                    }>
                        {move || status_text.get()}
                    </span>
                </div>
                <div class="pip-inspector-lines" role="region" aria-label="Code being inspected">
                    {move || active.get().then(|| view! {
                        <div class="pip-scan-beam" aria-hidden="true"></div>
                    })}
                    {move || {
                        let shown: Vec<String> = lines.get().into_iter().take(6).collect();
                        let list = if shown.is_empty() {
                            vec!["// Upload or paste code to start Pip's line-by-line inspection".to_string()]
                        } else {
                            shown
                        };
                        list.into_iter()
                            .enumerate()
                            .map(|(i, text)| {
                                view! {
                                    <div class="pip-code-line">
                                        <span class="pip-code-ln">{i + 1}</span>
                                        <span class="pip-code-tx">{text}</span>
                                    </div>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>
        </div>
    }
}
