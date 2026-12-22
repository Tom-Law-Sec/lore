//! Tap-Pip Pop-Out Live AI Tutor Drawer (`lore-web`).
//!
//! Sends every question straight to `POST {api_base}/api/ai/tutor` with full
//! conversation history, active course title, and screen context.
//! Zero canned demo answers: if `lore-api` or the configured AI provider is
//! unreachable, shows the exact error and a 1-tap link to AI Settings.

use leptos::prelude::*;
use lore_core::{PipTutorReply, PipTutorRequest};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::components::{Icon, Pip, PipState, PipTrigger, VisualDiagramView};
use crate::state::{
    extract_api_error, lore_fetch_json, resolve_api_url, use_course_catalog, use_game_state,
};

#[derive(Clone, Debug)]
enum DrawerEntry {
    Bot {
        user_text: String,
        reply: Box<PipTutorReply>,
    },
    Error {
        user_text: String,
        message: String,
    },
}

#[component]
pub fn PipHelpDrawer(
    open: RwSignal<bool>,
    context_label: Signal<String>,
    #[prop(optional)] is_active_quiz: Option<Signal<bool>>,
) -> impl IntoView {
    let catalog = use_course_catalog();
    let game_state = use_game_state();

    let pip_state = RwSignal::new(PipState::Idle);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    let input = RwSignal::new(String::new());
    let messages = RwSignal::new(Vec::<DrawerEntry>::new());
    let sending = RwSignal::new(false);

    let send_message = move |raw: String, want_diagram: bool| {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() || sending.get_untracked() {
            return;
        }
        input.set(String::new());
        sending.set(true);
        pip_state.set(PipState::Thinking);

        let history: Vec<(String, String)> = messages
            .get_untracked()
            .into_iter()
            .filter_map(|entry| match entry {
                DrawerEntry::Bot { user_text, reply } => Some((user_text, reply.explanation)),
                DrawerEntry::Error { .. } => None,
            })
            .collect();

        let course_title = catalog.get_untracked().active_course().title;
        let completed_lessons: Vec<String> = game_state
            .get_untracked()
            .completed_lessons
            .iter()
            .cloned()
            .collect();
        let req = PipTutorRequest {
            message: trimmed.clone(),
            course_title,
            current_context: Some(context_label.get_untracked()),
            completed_lessons,
            want_diagram,
            history,
            is_active_quiz: is_active_quiz.is_some_and(|s| s.get_untracked()),
        };
        let payload = serde_json::to_string(&req).unwrap_or_default();
        let url = resolve_api_url("/api/ai/tutor");
        let user_msg = trimmed.clone();

        let cb = Closure::once(move |ok: bool, status: u16, body: String| {
            sending.set(false);
            if ok && let Ok(reply) = serde_json::from_str::<PipTutorReply>(&body) {
                if reply.refused_direct_answer {
                    pip_trigger.set(Some(PipTrigger::Wrong));
                    pip_state.set(PipState::Idle);
                } else {
                    pip_state.set(PipState::Talking);
                }
                messages.update(|list| {
                    list.push(DrawerEntry::Bot {
                        user_text: user_msg,
                        reply: Box::new(reply),
                    });
                });
            } else {
                if input.try_get_untracked().is_some_and(|s| s.is_empty()) {
                    input.set(user_msg.clone());
                }
                let err_msg = extract_api_error(status, &body);
                pip_trigger.set(Some(PipTrigger::Wrong));
                pip_state.set(PipState::Idle);
                messages.update(|list| {
                    list.push(DrawerEntry::Error {
                        user_text: user_msg,
                        message: err_msg,
                    });
                });
            }
        });
        lore_fetch_json(&url, "POST", &payload, 365_000, &cb);
        cb.forget();
    };

    let quick_chips = [
        (
            "Explain this simply",
            "Explain this simply from the ground up.",
        ),
        (
            "Make a diagram",
            "Could you create a visual diagram to help explain this concept?",
        ),
        (
            "Give me a real example",
            "Give me one concrete, real-world example of this.",
        ),
    ];

    // Move focus into the dialog, and back to the button that opened it.
    let question = NodeRef::<leptos::html::Input>::new();
    let opener = StoredValue::new_local(None::<leptos::web_sys::HtmlElement>);
    Effect::new(move |_| {
        if open.get() {
            opener.set_value(document().active_element().and_then(|e| e.dyn_into().ok()));
            let focus = move || {
                if let Some(field) = question.try_get_untracked().flatten() {
                    let _ = field.focus();
                }
            };
            set_timeout(focus, std::time::Duration::ZERO);
        } else if let Some(button) = opener.try_get_value().flatten() {
            let _ = button.focus();
            opener.set_value(None);
        }
    });

    view! {
        {move || open.get().then(|| view! {
            <div
                class="pip-drawer-backdrop"
                role="dialog"
                aria-modal="true"
                aria-label="Ask Pip for guided help"
                data-testid="pip-help-drawer"
                on:click=move |_| open.set(false)
                on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                    if ev.key() == "Escape" {
                        open.set(false);
                    }
                }
            >
                <div
                    class="pip-drawer-sheet"
                    on:click=move |ev| ev.stop_propagation()
                >
                    <div class="pip-drawer-header">
                        <div class="pip-drawer-avatar">
                            <Pip state=pip_state.read_only() trigger=pip_trigger />
                        </div>
                        <div class="kit-copy">
                            <h2 class="pip-drawer-title">"Ask Pip"</h2>
                            <p class="kit-sub">
                                {move || format!("Context: {}", context_label.get())}
                            </p>
                        </div>
                        <button
                            type="button"
                            class="sub-back"
                            aria-label="Close Pip drawer"
                            data-testid="pip-drawer-close"
                            on:click=move |_| open.set(false)
                        >
                            <Icon icon=icondata::LuX />
                        </button>
                    </div>

                    <p class="pip-guardrail-banner" data-testid="pip-guardrail-banner">
                        <Icon icon=icondata::LuShieldCheck />
                        <span>
                            {move || if is_active_quiz.is_some_and(|s|s.get()) {
                                "Active quiz mode · Pip guides your reasoning and makes diagrams, without giving direct quiz answers."
                            } else {
                                "Live AI tutor · Ask anything about your course or any topic for clear explanations and diagrams."
                            }}
                        </span>
                    </p>

                    <div class="lab-term-chips" aria-label="Quick Pip prompts">
                        {quick_chips
                            .into_iter()
                            .map(|(label, prompt)| {
                                let want_d = label == "Make a diagram";
                                view! {
                                    <button
                                        type="button"
                                        class="chip"
                                        on:click=move |_| send_message(prompt.to_string(), want_d)
                                    >
                                        {label}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>

                    <div class="pip-drawer-messages">
                        {move || {
                            let list = messages.get();
                            if list.is_empty() {
                                return view! {
                                    <div class="pip-drawer-empty">
                                        <p>"Ask Pip anything — concepts, history, languages, code, or a diagram when you want to see it visually."</p>
                                    </div>
                                }.into_any();
                            }
                            list.into_iter()
                                .map(|entry| match entry {
                                    DrawerEntry::Bot { user_text, reply } => {
                                        let r = *reply;
                                        view! {
                                        <div class="pip-msg-group">
                                            <div class="pip-msg-user">{user_text}</div>
                                            <div class="pip-msg-bot">
                                                <div class="pip-msg-bot-head">
                                                    <span class="lab-title">{r.headline}</span>
                                                    {r.refused_direct_answer.then(|| view! {
                                                        <span class="pill-badge pill-coral pip-refusal-badge" data-testid="pip-refusal-badge">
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
                                        </div>
                                    }.into_any()
                                    }
                                    DrawerEntry::Error { user_text, message } => view! {
                                        <div class="pip-msg-group">
                                            <div class="pip-msg-user">{user_text}</div>
                                            <div class="pip-msg-bot pip-msg-error" data-testid="pip-drawer-error">
                                                <span class="lab-title">"Pip couldn't reach your AI provider"</span>
                                                <p class="pip-msg-body">{message}</p>
                                                <a href="/settings/ai" class="btn btn-ghost" on:click=move |_| open.set(false)>
                                                    "Open AI Settings"
                                                </a>
                                            </div>
                                        </div>
                                    }.into_any(),
                                })
                                .collect_view()
                                .into_any()
                        }}
                    </div>

                    <div class="pip-drawer-compose">
                        <input
                            type="text"
                            class="ta-input"
                            data-testid="pip-drawer-input"
                            aria-label="Your question for Pip"
                            node_ref=question
                            placeholder="Ask Pip anything..."
                            prop:value=move || input.get()
                            on:input=move |ev| input.set(event_target_value(&ev))
                            on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                                if ev.key() == "Enter" {
                                    ev.prevent_default();
                                    send_message(input.get_untracked(), false);
                                }
                            }
                        />
                        <button
                            type="button"
                            class="btn btn-amber pip-send-btn"
                            data-testid="pip-drawer-send"
                            disabled=move || sending.get()
                            on:click=move |_| send_message(input.get_untracked(), false)
                        >
                            {move || if sending.get() { "..." } else { "ASK" }}
                        </button>
                    </div>
                </div>
            </div>
        })}
    }
}
