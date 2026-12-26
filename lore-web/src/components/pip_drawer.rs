//! Tap-Pip Pop-Out Live AI Tutor Drawer (`lore-web`).
//!
//! Sends the question with up to eight recent turns on this task, its course
//! title and the visible lesson context. Exercise drafts are opt-in.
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Help {
    Ask,
    Hint,
    Clarify,
    Explain,
    Check,
    Diagram,
    Example,
    Solution,
}

impl Help {
    fn instruction(self) -> &'static str {
        match self {
            Self::Ask => "",
            Self::Hint => {
                "Give me just one small hint for the next step. Leave the reasoning and result to me."
            }
            Self::Clarify => {
                "Restate the task in plain words. Define the confusing term and say what I need to produce. Do not solve it."
            }
            Self::Explain => {
                "Explain the underlying idea from the beginning with a different example. Leave the current problem for me."
            }
            Self::Check => {
                "Review my reasoning. Identify the first step to reconsider and ask me a question about it. Do not supply the solution or confirm a final answer."
            }
            Self::Diagram => "Make a diagram showing how this idea works.",
            Self::Example => {
                "Give me one concrete example using different details so I can still work this out."
            }
            Self::Solution => {
                "I have tried the practice problem and want the worked solution. Explain each step, then give me a similar problem to try."
            }
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Check => "Paste your attempt or describe your steps…",
            Self::Clarify => "Which word or instruction is confusing?",
            Self::Hint => "Where did you get stuck? (optional)",
            Self::Explain => "What should Pip explain? (optional)",
            _ => "Ask a question or follow up…",
        }
    }
}

// Only inspect the two plain-text exercise controls. Never read arbitrary
// fields on a settings screen or submit an exercise from this dialog.
fn exercise_draft() -> Option<String> {
    let field = document()
        .query_selector(".lesson-exercise-area input:is(.fb-input,.ta-input)")
        .ok()??;
    let text = js_sys::Reflect::get(&field, &"value".into())
        .ok()?
        .as_string()?;
    (!text.trim().is_empty()).then_some(text)
}

// A long lesson can have several Ask Pip buttons. Prefer the actual section
// the learner chose, even when it falls beyond the general lesson summary.
fn opened_section() -> Option<String> {
    let stage = document()
        .active_element()?
        .closest(".teach-stage")
        .ok()??;
    let text = [
        ".lesson-heading",
        ".lesson-bubble-text",
        "pre.teach-example-pre",
    ]
    .into_iter()
    .filter_map(|selector| stage.query_selector(selector).ok()??.text_content())
    .collect::<Vec<_>>()
    .join("\n");
    (!text.is_empty()).then(|| text.chars().take(2400).collect())
}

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
    let help = RwSignal::new(Help::Ask);
    let checked = RwSignal::new(false);
    let confirm = RwSignal::new(false);
    let can_copy = RwSignal::new(false);
    let session = RwSignal::new(0_u64);
    let context = RwSignal::new(String::new());
    let active = Signal::derive(move || is_active_quiz.is_some_and(|s| s.get()));
    let question = NodeRef::<leptos::html::Textarea>::new();
    let thread = NodeRef::<leptos::html::Div>::new();
    let focus = move || {
        if let Some(field) = question.try_get_untracked().flatten() {
            let _ = field.focus();
        }
    };

    let send_message = move |mode: Help| {
        let quiz = active.get_untracked();
        let solution = mode == Help::Solution;
        if sending.get_untracked()
            || (solution && (quiz || !checked.get_untracked() || !confirm.get_untracked()))
        {
            return;
        }
        let raw = input.get_untracked();
        let trimmed = raw.trim();
        if (trimmed.is_empty() && matches!(mode, Help::Ask | Help::Check))
            || (solution && !trimmed.is_empty())
        {
            return;
        }
        let message = if mode == Help::Ask {
            trimmed.to_string()
        } else if trimmed.is_empty() {
            mode.instruction().to_string()
        } else {
            format!("{}\n\n{}", mode.instruction(), trimmed)
        };
        let generation = session.get_untracked();
        input.set(String::new());
        help.set(Help::Ask);
        checked.set(false);
        confirm.set(false);
        sending.set(true);
        pip_state.set(PipState::Thinking);

        let history = messages.with_untracked(|items| {
            items
                .iter()
                .rev()
                .filter_map(|entry| match entry {
                    DrawerEntry::Bot { user_text, reply } => {
                        Some((user_text.clone(), reply.explanation.clone()))
                    }
                    DrawerEntry::Error { .. } => None,
                })
                .take(8)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        });

        let course_title = catalog.get_untracked().active_course().title;
        let completed_lessons: Vec<String> = game_state
            .get_untracked()
            .completed_lessons
            .iter()
            .cloned()
            .collect();
        let req = PipTutorRequest {
            message: message.clone(),
            course_title,
            current_context: Some(context.get_untracked()),
            completed_lessons,
            want_diagram: mode == Help::Diagram,
            history,
            is_active_quiz: quiz,
        };
        let payload = serde_json::to_string(&req).unwrap_or_default();
        let url = resolve_api_url("/api/ai/tutor");
        let cb = Closure::once(move |ok: bool, status: u16, body: String| {
            if session.try_get_untracked() != Some(generation) {
                return;
            }
            sending.set(false);
            if ok && let Ok(reply) = serde_json::from_str::<PipTutorReply>(&body) {
                checked.set(mode == Help::Check && !quiz && !reply.refused_direct_answer);
                if reply.refused_direct_answer {
                    pip_trigger.set(Some(PipTrigger::Wrong));
                    pip_state.set(PipState::Idle);
                } else {
                    pip_state.set(PipState::Talking);
                }
                messages.update(|list| {
                    list.push(DrawerEntry::Bot {
                        user_text: message,
                        reply: Box::new(reply),
                    });
                });
            } else {
                if input.try_get_untracked().is_some_and(|s| s.is_empty()) {
                    input.set(raw);
                    if !solution {
                        help.set(mode);
                    }
                }
                let err_msg = extract_api_error(status, &body);
                pip_trigger.set(Some(PipTrigger::Wrong));
                pip_state.set(PipState::Idle);
                messages.update(|list| {
                    list.push(DrawerEntry::Error {
                        user_text: message,
                        message: err_msg,
                    });
                });
            }
        });
        lore_fetch_json(&url, "POST", &payload, 365_000, &cb);
        cb.forget();
    };

    let ask = move || send_message(help.get_untracked());
    // Keep an unfinished question when reopening this drawer, but never send
    // it or a late answer into a different exercise or course.
    let previous = StoredValue::new(None::<(String, String, bool, String)>);
    let section = Memo::new(move |_| if open.get() { opened_section() } else { None });
    Effect::new(move |_| {
        if !open.get() {
            confirm.set(false);
            return;
        }
        let label = section.get().unwrap_or_else(|| context_label.get());
        let quiz = active.get();
        let exercise = document()
            .query_selector(".lesson-exercise-area")
            .ok()
            .flatten()
            .and_then(|el| el.get_attribute("data-exercise-id"))
            .unwrap_or_default();
        let identity = (
            catalog.get().active_course().id,
            label.clone(),
            quiz,
            exercise,
        );
        if previous.with_value(|old| old.as_ref() != Some(&identity)) {
            previous.set_value(Some(identity));
            session.update(|n| *n += 1);
            context.set(label);
            messages.set(Vec::new());
            input.set(String::new());
            sending.set(false);
            help.set(Help::Ask);
            checked.set(false);
            confirm.set(false);
            pip_state.set(PipState::Idle);
        }
        can_copy.set(quiz && exercise_draft().is_some());
    });

    Effect::new(move |_| {
        let count = messages.with(Vec::len);
        if open.get() && count > 0 {
            set_timeout(
                move || {
                    if let Some(el) = thread.try_get_untracked().flatten()
                        && let Some(last) = el.last_element_child()
                    {
                        last.scroll_into_view();
                    }
                },
                std::time::Duration::ZERO,
            );
        }
    });

    // Move focus into the dialog, and back to the button that opened it.
    let opener = StoredValue::new_local(None::<leptos::web_sys::HtmlElement>);
    Effect::new(move |_| {
        if open.get() {
            opener.set_value(document().active_element().and_then(|e| e.dyn_into().ok()));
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
                    class="pip-drawer-sheet pip-clarify"
                    on:click=move |ev| ev.stop_propagation()
                >
                    <div class="pip-drawer-header">
                        <div class="pip-drawer-avatar">
                            <Pip state=pip_state.read_only() trigger=pip_trigger />
                        </div>
                        <div class="kit-copy">
                            <h2 class="pip-drawer-title">"Ask Pip"</h2>
                            <p class="kit-sub pip-clarify-context">
                                {move || context.get().lines().next().unwrap_or_default().chars().take(120).collect::<String>()}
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
                            {move || if active.get() {
                                "Active quiz mode · Get a clue without revealing the answer. Your work stays in place."
                            } else {
                                "Live AI tutor · Ask about this step or practise with an example of your own."
                            }}
                        </span>
                    </p>

                    <div class="clarify-options" role="group" aria-label="How can Pip help?">
                        {[
                            ("Hint", Help::Hint),
                            ("Clarify", Help::Clarify),
                            ("Explain", Help::Explain),
                            ("Check my working", Help::Check),
                            ("Diagram", Help::Diagram),
                            ("Example", Help::Example),
                        ]
                            .into_iter()
                            .map(|(label, mode)| {
                                view! {
                                    <button
                                        type="button"
                                        aria-pressed=move || (help.get() == mode).to_string()
                                        on:click=move |_| {
                                            help.update(|selected| *selected = if *selected == mode {Help::Ask} else {mode});
                                            confirm.set(false);
                                            focus();
                                        }
                                    >
                                        {label}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>

                    <div class="pip-drawer-messages" role="log" aria-label="Conversation with Pip" node_ref=thread>
                        {move || {
                            let list = messages.get();
                            if list.is_empty() {
                                return view! {
                                    <div class="pip-drawer-empty">
                                        <p>{move || match help.get() {
                                            Help::Ask => "Choose a tool, or type your own question below.",
                                            Help::Check => "Show your steps. Pip will point out where to look again.",
                                            _ => help.get().instruction(),
                                        }}</p>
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
                    {move || (can_copy.get() && help.get() == Help::Check && input.with(String::is_empty)).then(||view!{
                        <button class="clarify-copy" type="button" on:click=move |_| {
                            if let Some(text) = exercise_draft() {
                                input.set(text.chars().take(4000).collect());
                                focus();
                            }
                        }>"Use my draft for review"</button>
                    })}
                    {move || (checked.get() && !active.get() && input.with(String::is_empty) && help.get() == Help::Ask).then(||view!{
                        <div class="clarify-solution">
                            {move || if confirm.get() {
                                view!{
                                    <span>"See the full solution now?"</span>
                                    <button type="button" on:click=move |_| confirm.set(false)>"Keep trying"</button>
                                    <button type="button" on:click=move |_| send_message(Help::Solution)>"Yes, show me"</button>
                                }.into_any()
                            } else {
                                view!{<button type="button" on:click=move |_| confirm.set(true)>"Request worked solution"</button>}.into_any()
                            }}
                        </div>
                    })}
                    {move || sending.get().then(||view!{<span class="clarify-status" role="status">"Pip is thinking…"</span>})}
                    <div class="pip-drawer-compose">
                        <textarea
                            rows="2"
                            maxlength="4000"
                            class="ta-input"
                            data-testid="pip-drawer-input"
                            data-dictation="clarify"
                            aria-label="Your question for Pip"
                            node_ref=question
                            placeholder=move || help.get().placeholder()
                            prop:value=move || input.get()
                            on:input=move |ev| {
                                input.set(event_target_value(&ev));
                                confirm.set(false);
                            }
                            on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                                if ev.key() == "Enter" && !ev.is_composing() && (ev.ctrl_key() || ev.meta_key()) {
                                    ev.prevent_default();
                                    ask();
                                }
                            }
                        ></textarea>
                        <div data-mic-for="clarify"></div>
                        <button
                            type="button"
                            class="btn btn-amber pip-send-btn"
                            data-testid="pip-drawer-send"
                            disabled=move || sending.get() || (matches!(help.get(),Help::Ask|Help::Check) && input.with(|s|s.trim().is_empty()))
                            on:click=move |_| ask()
                        >
                            {move || if sending.get() { "..." } else { "ASK" }}
                        </button>
                    </div>
                </div>
            </div>
        })}
    }
}
