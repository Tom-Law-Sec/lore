//! Real AI Onboarding & Course Kit screens (`lore-web`).
//!
//! Zero fake/placeholder courses:
//! 1. `ConnectAi` (first launch): Lore Server URL, any of 5 AI providers (Local `llama-swap`/
//!    `llama-server`, Claude, ChatGPT, Gemini, Antigravity), optional API key stored `chmod 600`
//!    on `lore-host`, and a live `TEST CONNECTION` button.
//! 2. `Intake`: free-form "I want to learn..." + Why + Daily/Weekly schedule.
//! 3. `Refine`: calls REAL `POST /api/ai/refine` (65s timeout). On failure, displays the exact
//!    error and a button to open AI Settings — never invents fake generic plans.
//! 4. `Placement`: self-rated level + topic-specific diagnostic question returned by the AI.
//! 5. `Building`: starts REAL two-phase async `POST /api/courses/generate` and polls
//!    `GET /api/courses/jobs/{job_id}` every 1500ms. Releases the learner immediately once
//!    Unit 1 is fully built; Units 2–4 keep building in the background on `lore-host`.
//! 6. `/kit/:course_id`: displays the course's verified kit items and starts the real course.

use std::collections::BTreeSet;

use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use lore_core::{
    AiProviderKind, Course, CourseSchedule, DownloadAction, GoalRefineRequest, GoalRefinement,
    KitCategory, Platform, StudyCadence, kit_items_for_course, mask_secret,
    required_inspectors_for_topic, visible_download_action,
};
use serde::Deserialize;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;

use crate::components::{Icon, Pip, PipState, PipTrigger};
use crate::state::{
    CustomCourseDraft, extract_api_error, load_course_draft, lore_fetch_json, resolve_api_url,
    save_course_draft, seed_deck_for_course, use_ai_settings, use_ai_setup_done,
    use_course_catalog, use_server_url, use_srs_deck,
};

#[wasm_bindgen(inline_js = "
export function lore_is_android() {
    try { return /android/i.test(navigator.userAgent || ''); } catch (_) { return false; }
}
export function lore_onboard_timeout(ms, cb) {
    setTimeout(cb, ms);
}
")]
extern "C" {
    fn lore_is_android() -> bool;
    fn lore_onboard_timeout(ms: u32, cb: &Closure<dyn FnMut()>);
}

fn current_platform() -> Platform {
    if lore_is_android() {
        Platform::Android
    } else {
        Platform::Linux
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnboardStep {
    ConnectAi,
    Intake,
    Refine,
    Placement,
    Building,
}

#[derive(Deserialize, Clone, Debug)]
struct GenerateAcceptedDto {
    job_id: String,
    course_id: String,
}

#[derive(Deserialize, Clone, Debug)]
struct CourseJobDto {
    stage: String,
    detail: String,
    progress_pct: u32,
    status: String,
    error: Option<String>,
    course: Option<Course>,
}

/// Connect AI (on first launch) → Intake → REAL AI Refine → Placement → REAL Unit 1 Build.
#[component]
pub fn NewCoursePage(#[prop(default = false)] first_launch: bool) -> impl IntoView {
    let ai_settings = use_ai_settings();
    let ai_setup_done = use_ai_setup_done();
    let server_url = use_server_url();
    let catalog = use_course_catalog();
    let srs_deck = use_srs_deck();

    let initial_step = if first_launch && !ai_setup_done.get_untracked() {
        OnboardStep::ConnectAi
    } else {
        OnboardStep::Intake
    };
    let step = RwSignal::new(initial_step);

    // Step 0: AI Connection state
    let init_cfg = ai_settings.get_untracked().active_config();
    let ai_selected = RwSignal::new(ai_settings.get_untracked().active);
    let ai_url = RwSignal::new(init_cfg.base_url);
    let ai_endpoint = RwSignal::new(init_cfg.endpoint_path);
    let ai_model = RwSignal::new(init_cfg.model);
    let ai_key = RwSignal::new(String::new());
    // Provider discovery may finish after the form mounts. Never overwrite edits.
    let edited = RwSignal::new(false);
    Effect::new(move |_| {
        let remote = ai_settings.get();
        if !edited.get_untracked() {
            let cfg = remote.active_config();
            ai_selected.set(remote.active);
            ai_url.set(cfg.base_url);
            ai_endpoint.set(cfg.endpoint_path);
            ai_model.set(cfg.model);
        }
    });

    let ai_status = RwSignal::new(String::new());
    let ai_status_ok = RwSignal::new(true);

    // Shared onboarding signals
    let pip_state = RwSignal::new(PipState::Idle);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    let topic = RwSignal::new(String::new());
    let reason = RwSignal::new("Just curious");
    let cadence = RwSignal::new(StudyCadence::Daily);
    let sessions_per_week = RwSignal::new(2u8);
    let selected_days = RwSignal::new(vec!["Tue".to_string(), "Thu".to_string()]);
    let session_minutes = RwSignal::new(30u32);
    let level = RwSignal::new("Beginner");
    let refinement_notes = RwSignal::new(Vec::<String>::new());
    let refine_input = RwSignal::new(String::new());
    let diagnostic_choice = RwSignal::new(None::<usize>);

    // Real AI refine state
    let refined = RwSignal::new(None::<GoalRefinement>);
    let refine_loading = RwSignal::new(false);
    let refine_error = RwSignal::new(None::<String>);

    // Real async Unit 1 build state
    let build_stage = RwSignal::new("queued".to_string());
    let build_detail = RwSignal::new("Preparing real course generation...".to_string());
    let build_pct = RwSignal::new(0u32);
    let build_status = RwSignal::new("idle".to_string()); // idle | running | unit1_ready | error
    let build_error = RwSignal::new(None::<String>);
    let built_course = RwSignal::new(None::<Course>);

    let navigate = use_navigate();

    let idea_chips = [
        "British Empire history",
        "Russian for beginners",
        "Japanese for a trip to Tokyo",
        "Rust ownership",
        "Wireshark packet analysis",
    ];
    let reasons = ["Travel", "Career", "Exam", "Just curious"];
    let daily_lengths: [(u32, &str); 5] = [
        (10, "10 min"),
        (30, "30 min"),
        (60, "1 hr"),
        (120, "2 hr"),
        (180, "3 hr"),
    ];
    let weekly_lengths: [(u32, &str); 5] = [
        (30, "30 min"),
        (60, "1 hr"),
        (90, "1.5 hr"),
        (120, "2 hr"),
        (180, "3 hr"),
    ];
    let week_days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let levels = ["Beginner", "Some basics", "Intermediate"];

    let schedule = Memo::new(move |_| {
        let lower = topic.get().to_lowercase();
        let practical_heavy = lower.contains("rust")
            || lower.contains("c++")
            || lower.contains("cpp")
            || lower.contains("python")
            || lower.contains("js")
            || lower.contains("web")
            || lower.contains("wireshark")
            || lower.contains("nmap")
            || lower.contains("cyber");
        CourseSchedule::new(
            cadence.get(),
            sessions_per_week.get(),
            selected_days.get(),
            session_minutes.get(),
            practical_heavy,
        )
    });

    let refine_turn = StoredValue::new(0u32);
    let call_real_refine = move || {
        let raw_topic = topic.get_untracked().trim().to_string();
        if raw_topic.is_empty() {
            return;
        }
        let turn = refine_turn.get_value().wrapping_add(1);
        refine_turn.set_value(turn);
        refine_loading.set(true);
        refine_error.set(None);
        pip_state.set(PipState::Thinking);

        let payload = serde_json::to_string(&GoalRefineRequest {
            raw_topic,
            reason: reason.get_untracked().to_string(),
            daily_goal: format!("{} min", schedule.get_untracked().session_minutes),
            refinement_notes: refinement_notes.get_untracked(),
        })
        .unwrap_or_default();

        let url = resolve_api_url("/api/ai/refine");
        let cb = Closure::once(move |ok: bool, status: u16, body: String| {
            // A slow reply about an earlier topic must not replace the current one.
            if refine_turn.try_get_value() != Some(turn) {
                return;
            }
            refine_loading.set(false);
            if ok && let Ok(plan) = serde_json::from_str::<GoalRefinement>(&body) {
                refined.set(Some(plan));
                refine_error.set(None);
                pip_state.set(PipState::Talking);
            } else {
                let err = extract_api_error(status, &body);
                refine_error.set(Some(err));
                pip_trigger.set(Some(PipTrigger::Wrong));
                pip_state.set(PipState::Idle);
            }
        });
        lore_fetch_json(&url, "POST", &payload, 275_000, &cb);
        cb.forget();
    };

    let poll_job_fn = StoredValue::new(0u32);
    let start_real_build = move || {
        let raw_topic = topic.get_untracked().trim().to_string();
        if raw_topic.is_empty() {
            return;
        }
        let gen_id = poll_job_fn.get_value().wrapping_add(1);
        poll_job_fn.set_value(gen_id);

        build_status.set("running".into());
        build_stage.set("queued".into());
        build_detail.set("Starting real AI course generation...".into());
        build_pct.set(5);
        build_error.set(None);
        built_course.set(None);
        pip_state.set(PipState::Reading);

        let cur_ref = refined.get_untracked();
        let desired_title = cur_ref
            .as_ref()
            .map(|r| r.refined_title.clone())
            .unwrap_or_else(|| raw_topic.clone());
        let sched = schedule.get_untracked();
        let mut notes = refinement_notes.get_untracked();
        if let (Some(r), Some(i)) = (cur_ref, diagnostic_choice.get_untracked())
            && let Some(answer) = r.diagnostic_options.get(i)
        {
            let guidance = match r
                .diagnostic_correct
                .filter(|j| *j < r.diagnostic_options.len())
            {
                Some(j) if j == i => "Correct. Use a short recap and progress to application.",
                Some(_) => "Incorrect. Teach this prerequisite first, then recheck it.",
                None => "Assess this answer and adapt Unit 1 to it.",
            };
            notes.push(format!(
                "Placement: {} Learner chose: {}. {}",
                r.diagnostic_question, answer, guidance
            ));
        }

        let payload = serde_json::json!({
            "topic": raw_topic,
            "title": desired_title,
            "reason": reason.get_untracked(),
            "level": level.get_untracked(),
            "daily_goal": format!("{} min", sched.session_minutes),
            "refinement_notes": notes,
        })
        .to_string();

        let gen_url = resolve_api_url("/api/courses/generate");
        let start_cb = Closure::once(move |ok: bool, status: u16, body: String| {
            if !ok {
                build_status.set("error".into());
                build_error.set(Some(extract_api_error(status, &body)));
                pip_trigger.set(Some(PipTrigger::Wrong));
                pip_state.set(PipState::Idle);
                return;
            }
            let Ok(acc) = serde_json::from_str::<GenerateAcceptedDto>(&body) else {
                build_status.set("error".into());
                build_error.set(Some("Invalid response from /api/courses/generate".into()));
                return;
            };

            let job_url = resolve_api_url(&format!("/api/courses/jobs/{}", acc.job_id));
            fn schedule_poll(
                gen_id: u32,
                poll_token: StoredValue<u32>,
                job_url: String,
                course_id: String,
                build_stage: RwSignal<String>,
                build_detail: RwSignal<String>,
                build_pct: RwSignal<u32>,
                build_status: RwSignal<String>,
                build_error: RwSignal<Option<String>>,
                built_course: RwSignal<Option<Course>>,
                pip_state: RwSignal<PipState>,
                pip_trigger: RwSignal<Option<PipTrigger>>,
                catalog: RwSignal<crate::state::CourseCatalog>,
                srs_deck: RwSignal<Vec<lore_core::SrsCard>>,
                failures: u32,
            ) {
                let job_url_for_cb = job_url.clone();
                let cb = Closure::once(move |ok: bool, status: u16, body: String| {
                    let watching = poll_token.try_get_value();
                    if watching.is_some_and(|current| current != gen_id) {
                        return;
                    }
                    let course_id_next = course_id.clone();
                    let again = move |failures: u32| {
                        let tcb = Closure::once(move || {
                            schedule_poll(
                                gen_id,
                                poll_token,
                                job_url_for_cb,
                                course_id_next,
                                build_stage,
                                build_detail,
                                build_pct,
                                build_status,
                                build_error,
                                built_course,
                                pip_state,
                                pip_trigger,
                                catalog,
                                srs_deck,
                                failures,
                            );
                        });
                        lore_onboard_timeout(if failures > 0 { 5000 } else { 1500 }, &tcb);
                        tcb.forget();
                    };
                    // The learner left this screen. Keep watching so the finished
                    // course still appears on their path.
                    if watching.is_none() {
                        let job = serde_json::from_str::<CourseJobDto>(&body).ok();
                        match job.filter(|_| ok) {
                            Some(job) if job.status == "unit1_ready" || job.status == "ready" => {
                                if let Some(c) = job.course {
                                    seed_deck_for_course(&srs_deck, &c);
                                    catalog.update(|cat| cat.upsert_preserve_active(c));
                                }
                            }
                            Some(job) if job.status == "error" => {}
                            Some(_) => again(0),
                            None if failures < 60 => again(failures + 1),
                            None => {}
                        }
                        return;
                    }
                    // A sleeping phone or a restarting server is not a failed build.
                    // Reporting one here led people to start a second paid build.
                    if !ok && (status == 0 || status >= 500) && failures < 60 {
                        build_detail.set("Connection lost. Checking again…".into());
                        again(failures + 1);
                        return;
                    }
                    if !ok {
                        build_status.set("error".into());
                        build_error.set(Some(extract_api_error(status, &body)));
                        pip_state.set(PipState::Idle);
                        return;
                    }
                    let Ok(job) = serde_json::from_str::<CourseJobDto>(&body) else {
                        build_status.set("error".into());
                        build_error.set(Some("Malformed job status JSON.".into()));
                        return;
                    };
                    if job.status == "running"
                        && built_course.get_untracked().is_none()
                        && let Some(outline) = job.course.as_ref()
                    {
                        built_course.set(Some(outline.clone()));
                    }
                    build_stage.set(job.stage);
                    build_detail.set(job.detail);
                    build_pct.set(job.progress_pct);

                    if job.status == "unit1_ready" || job.status == "ready" {
                        build_status.set("unit1_ready".into());
                        pip_trigger.set(Some(PipTrigger::Correct));
                        pip_state.set(PipState::Complete);
                        if let Some(c) = job.course {
                            seed_deck_for_course(&srs_deck, &c);
                            built_course.set(Some(c));
                        }
                        return;
                    }
                    if job.status == "error" {
                        build_status.set("error".into());
                        build_error
                            .set(Some(job.error.unwrap_or_else(|| {
                                format!("Course {course_id} failed to build.")
                            })));
                        pip_trigger.set(Some(PipTrigger::Wrong));
                        pip_state.set(PipState::Idle);
                        return;
                    }

                    // Keep polling while Unit 1 builds.
                    again(0);
                });
                lore_fetch_json(&job_url, "GET", "", 15_000, &cb);
                cb.forget();
            }

            schedule_poll(
                gen_id,
                poll_job_fn,
                job_url,
                acc.course_id,
                build_stage,
                build_detail,
                build_pct,
                build_status,
                build_error,
                built_course,
                pip_state,
                pip_trigger,
                catalog,
                srs_deck,
                0,
            );
        });
        lore_fetch_json(&gen_url, "POST", &payload, 20_000, &start_cb);
        start_cb.forget();
    };

    let on_close_or_back = move |ev: leptos::ev::MouseEvent| match step.get_untracked() {
        OnboardStep::ConnectAi => {}
        OnboardStep::Intake => {
            if first_launch {
                ev.prevent_default();
                step.set(OnboardStep::ConnectAi);
                pip_state.set(PipState::Idle);
            }
        }
        OnboardStep::Refine => {
            ev.prevent_default();
            step.set(OnboardStep::Intake);
            pip_state.set(PipState::Idle);
        }
        OnboardStep::Placement => {
            ev.prevent_default();
            step.set(OnboardStep::Refine);
            pip_state.set(PipState::Talking);
        }
        OnboardStep::Building => {
            ev.prevent_default();
            step.set(OnboardStep::Placement);
            pip_state.set(PipState::Listening);
        }
    };

    let progress_width = move || match step.get() {
        OnboardStep::ConnectAi => "width: 10%".to_string(),
        OnboardStep::Intake => "width: 28%".to_string(),
        OnboardStep::Refine => "width: 50%".to_string(),
        OnboardStep::Placement => "width: 72%".to_string(),
        OnboardStep::Building => format!("width: {}%", build_pct.get().max(15)),
    };

    let on_intake_next = move |_| {
        if topic.get_untracked().trim().is_empty() {
            return;
        }
        refinement_notes.set(Vec::new());
        refine_input.set(String::new());
        refined.set(None);
        step.set(OnboardStep::Refine);
        call_real_refine();
    };

    let on_add_refine_note = move |_| {
        let note = refine_input.get_untracked().trim().to_string();
        if note.is_empty() {
            return;
        }
        refinement_notes.update(|list| {
            if !list.contains(&note) {
                list.push(note);
            }
        });
        refine_input.set(String::new());
        call_real_refine();
    };

    let on_refine_next = move |_| {
        diagnostic_choice.set(None);
        step.set(OnboardStep::Placement);
        pip_state.set(PipState::Listening);
    };

    let on_placement_next = move |_| {
        step.set(OnboardStep::Building);
        start_real_build();
    };

    let on_placement_skip = move |_| {
        level.set("Beginner");
        diagnostic_choice.set(None);
        step.set(OnboardStep::Building);
        start_real_build();
    };

    view! {
        <div class="lesson-app" data-testid="new-course-page">
            <header class="lesson-header">
                <a
                    href="/"
                    class="lesson-close"
                    aria-label="Back"
                    on:click=on_close_or_back
                >
                    <Icon icon=icondata::LuX />
                </a>
                <div class="lesson-progress">
                    <div class="onboard-progress-fill" style=progress_width></div>
                </div>
            </header>

            {move || match step.get() {
                OnboardStep::ConnectAi => {
                    let select_prov = move |kind: AiProviderKind| {
                        edited.set(true);
        ai_selected.set(kind);
                        let cfg = ai_settings
                            .get_untracked()
                            .get(kind)
                            .cloned()
                            .unwrap_or_else(|| lore_core::AiProviderPublicConfig::default_for(kind));
                        ai_url.set(cfg.base_url);
                        ai_endpoint.set(cfg.endpoint_path);
                        ai_model.set(cfg.model);
                        ai_key.set(String::new());
                        ai_status.set(String::new());
                    };
                    let run_test = move |advance: bool| {
                        let api_url = resolve_api_url("/api/ai/test");
                        let cb = Closure::once(move |ok: bool, code: u16, body: String| {
                            if ok && let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                                let good = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                                let detail = v.get("detail").and_then(|x| x.as_str()).unwrap_or("");
                                ai_status_ok.set(good);
                                if good && advance {
                                    ai_setup_done.set(true);
                                    step.set(OnboardStep::Intake);
                                    pip_state.set(PipState::Talking);
                                }
                                ai_status.set(if good {
                                    format!("✓ Connected: {detail}")
                                } else {
                                    format!("✕ Not connected: {detail}")
                                });
                            } else {
                                ai_status_ok.set(false);
                                ai_status.set(format!("✕ Test failed: {}", extract_api_error(code, &body)));
                            }
                        });
                        lore_fetch_json(&api_url, "POST", "{}", 225_000, &cb);
                        cb.forget();
                    };
                    let save_provider = move |advance: bool, test_after: bool| {
                        let kind = ai_selected.get_untracked();
                        let url_val = ai_url.get_untracked();
                        let endpoint_val = ai_endpoint.get_untracked().trim().to_string();
                        let model_val = ai_model.get_untracked();
                        let raw_key = ai_key.get_untracked();
                        let hint = mask_secret(&raw_key);
                        let has_key = !raw_key.trim().is_empty();
                        ai_settings.update(|st| {
                            st.active = kind;
                            let entry = st.get_mut(kind);
                            entry.base_url = url_val.clone();
                            entry.endpoint_path = if endpoint_val.is_empty() {
                                kind.default_endpoint_path().to_string()
                            } else {
                                endpoint_val.clone()
                            };
                            entry.model = model_val.clone();
                            if has_key {
                                entry.key_configured = true;
                                entry.key_hint = hint;
                            }
                        });
                        let payload = serde_json::json!({
                            "active": kind,
                            "provider": kind,
                            "base_url": url_val,
                            "endpoint_path": endpoint_val,
                            "model": model_val,
                            "api_key": if has_key { Some(raw_key) } else { None::<String> }
                        })
                        .to_string();
                        ai_key.set(String::new());
                        ai_status_ok.set(true);
                        ai_status.set("Saving provider to lore-api...".into());

                        let api_url = resolve_api_url("/api/ai/providers");
                        let cb = Closure::once(move |ok: bool, code: u16, body: String| {
                            if ok {
                                ai_status_ok.set(true);
                                ai_status.set("✓ Saved to lore-host (key chmod 600).".into());
                                if test_after || advance {
                                    ai_status.set("Checking model response…".into());
                                    run_test(advance);
                                }
                            } else {
                                ai_status_ok.set(false);
                                ai_status.set(format!("Could not save: {}", extract_api_error(code, &body)));
                            }
                        });
                        lore_fetch_json(&api_url, "PUT", &payload, 10_000, &cb);
                        cb.forget();
                    };
                    let test_conn = move |_| save_provider(false, true);
                    view! {
                        <>
                            <main class="onboard-main" data-testid="onboard-connect-ai">
                                <div class="lesson-prompt-row">
                                    <div class="lesson-pip-wrap">
                                        <Pip state=pip_state.read_only() trigger=pip_trigger />
                                    </div>
                                    <div class="lesson-bubble">
                                        <p class="lesson-bubble-text">"Welcome to Lore! Connect your local model or cloud AI provider so I can research sources and build real courses."</p>
                                    </div>
                                </div>

                                <div class="onboard-group">
                                    <label class="onboard-label" for="onboard-server-url">"LORE SERVER URL"</label>
                                    <input
                                        id="onboard-server-url"
                                        type="text"
                                        class="ta-input"
                                        placeholder="This server"
                                        prop:value=move || server_url.get()
                                        readonly=true
                                    />
                                </div>

                                <div class="onboard-group">
                                    <details><summary class="onboard-label">"Use a ChatGPT or Antigravity subscription, or work with Claude"</summary>
                                        <div data-team-url=resolve_api_url("/api/ai/team")></div>
                                        <button type="button" class="btn-primary" on:click=move |_| { ai_setup_done.set(true); step.set(OnboardStep::Intake); pip_state.set(PipState::Idle); }>"Continue with saved team"</button>
                                    </details>
                                    <span class="onboard-label">"CHOOSE AI PROVIDER"</span>
                                    <div class="chip-row">
                                        {AiProviderKind::all()
                                            .into_iter()
                                            .map(|kind| {
                                                view! {
                                                    <button
                                                        type="button"
                                                        class=move || {
                                                            if ai_selected.get() == kind {
                                                                "chip onboard-chip-active"
                                                            } else {
                                                                "chip"
                                                            }
                                                        }
                                                        data-testid=format!("onboard-ai-{}", kind.id())
                                                        on:click=move |_| select_prov(kind)
                                                    >
                                                        {kind.label()}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                    <p class="onboard-note">{move || ai_selected.get().tagline()}</p>
                                </div>

                                <crate::pages::setup_guides::SetupGuide provider_id=Signal::derive(move || ai_selected.get().id().to_string()) />

                                <div class="onboard-group">
                                    <label class="onboard-label" for="onboard-ai-url">"SERVER URL"</label>
                                    <input
                                        id="onboard-ai-url"
                                        type="text"
                                        class="ta-input"
                                        placeholder="e.g. http://127.0.0.1:11434 or http://127.0.0.1:8080"
                                        prop:value=move || ai_url.get()
                                        on:input=move |ev| { edited.set(true); ai_url.set(event_target_value(&ev)); }
                                    />
                                    <label class="onboard-label" for="onboard-ai-endpoint">"ENDPOINT PATH / URL"</label>
                                    <input
                                        id="onboard-ai-endpoint"
                                        type="text"
                                        class="ta-input"
                                        data-testid="onboard-ai-endpoint"
                                        placeholder="/v1/chat/completions or full endpoint URL"
                                        prop:value=move || ai_endpoint.get()
                                        on:input=move |ev| { edited.set(true); ai_endpoint.set(event_target_value(&ev)); }
                                    />
                                    <label class="onboard-label" for="onboard-ai-model">"MODEL"</label>
                                    <input
                                        id="onboard-ai-model"
                                        type="text"
                                        class="ta-input"
                                        placeholder="Blank = auto-detect"
                                        prop:value=move || ai_model.get()
                                        on:input=move |ev| { edited.set(true); ai_model.set(event_target_value(&ev)); }
                                    />
                                    <label class="onboard-label" for="onboard-ai-key">
                                        {move || if ai_selected.get().requires_key() {
                                            "API KEY / TOKEN (STORED CHMOD 600 ON YOUR SERVER)"
                                        } else {
                                            "OPTIONAL API KEY / TOKEN"
                                        }}
                                    </label>
                                    <input
                                        id="onboard-ai-key"
                                        type="password"
                                        class="ta-input"
                                        placeholder="Never stored in browser"
                                        prop:value=move || ai_key.get()
                                        on:input=move |ev| { edited.set(true); ai_key.set(event_target_value(&ev)); }
                                    />
                                    <button
                                        type="button"
                                        class="btn btn-ghost"
                                        data-testid="onboard-ai-test"
                                        on:click=test_conn
                                    >
                                        "TEST CONNECTION"
                                    </button>
                                    {move || {
                                        let s = ai_status.get();
                                        (!s.is_empty()).then(|| view! {
                                            <p
                                                class=if ai_status_ok.get() { "onboard-note" } else { "practical-feedback practical-feedback-warn" }
                                                role="status"
                                            >
                                                {s}
                                            </p>
                                        })
                                    }}
                                </div>
                            </main>

                            <footer class="lesson-footer onboard-footer-stack">
                                <button
                                    type="button"
                                    class="btn btn-amber lesson-check-btn"
                                    data-testid="onboard-ai-continue"
                                    on:click=move |_| save_provider(true, false)
                                >
                                    "SAVE & CONTINUE"
                                </button>
                                <button
                                    type="button"
                                    class="onboard-skip-btn"
                                    data-testid="onboard-ai-skip"
                                    on:click=move |_| {
                                        ai_setup_done.set(true);
                                        step.set(OnboardStep::Intake);
                                        pip_state.set(PipState::Idle);
                                    }
                                >
                                    "Skip for now (configure AI later in Settings)"
                                </button>
                            </footer>
                        </>
                    }.into_any()
                }
                OnboardStep::Intake => {
                    let topic_empty = move || topic.get().trim().is_empty();
                    view! {
                        <>
                            <main class="onboard-main">
                                <div class="lesson-prompt-row">
                                    <div class="lesson-pip-wrap">
                                        <Pip state=pip_state.read_only() trigger=pip_trigger />
                                    </div>
                                    <div class="lesson-bubble">
                                        <p class="lesson-bubble-text">"Type anything you want to learn. Your AI will research sources & YouTube explainers and build a real course."</p>
                                    </div>
                                </div>

                                <div class="ai-active-row">
                                    <a href="/settings/ai" class="onboard-ai-pill" data-testid="onboard-ai-pill">
                                        <Icon icon=icondata::LuSparkles />
                                        <span>{move || format!("AI: {}", ai_settings.get().active.label())}</span>
                                        <Icon icon=icondata::LuChevronRight />
                                    </a>
                                </div>

                                <div class="onboard-group">
                                    <label class="onboard-label" for="topic-input">"I WANT TO LEARN..."</label>
                                    <input
                                        id="topic-input"
                                        type="text"
                                        class="ta-input onboard-topic-input"
                                        data-testid="topic-input"
                                        placeholder="e.g. British Empire, Russian, Rust async, calculus..."
                                        prop:value=move || topic.get()
                                        on:focus=move |_| pip_state.set(PipState::Listening)
                                        on:blur=move |_| pip_state.set(PipState::Idle)
                                        on:input=move |ev| topic.set(event_target_value(&ev))
                                    />
                                    <span class="onboard-sub-label">"OR TRY AN IDEA"</span>
                                    <div class="chip-row">
                                        {idea_chips
                                            .into_iter()
                                            .map(|qt| {
                                                view! {
                                                    <button
                                                        type="button"
                                                        class="onboard-chip"
                                                        on:click=move |_| topic.set(qt.to_string())
                                                    >
                                                        {qt}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>

                                <div class="onboard-group">
                                    <span class="onboard-label">"WHY?"</span>
                                    <div class="onboard-grid-2">
                                        {reasons
                                            .into_iter()
                                            .map(|r| {
                                                let selected = move || reason.get() == r;
                                                view! {
                                                    <button
                                                        type="button"
                                                        aria-pressed=move || selected().to_string()
                                                        class=move || {
                                                            if selected() {
                                                                "onboard-choice onboard-choice-active"
                                                            } else {
                                                                "onboard-choice"
                                                            }
                                                        }
                                                        on:click=move |_| reason.set(r)
                                                    >
                                                        {r}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>

                                <div class="onboard-group">
                                    <span class="onboard-label">"STUDY SCHEDULE"</span>
                                    <div class="onboard-grid-2">
                                        <button
                                            type="button"
                                            data-testid="cadence-daily"
                                            class=move || {
                                                if cadence.get() == StudyCadence::Daily {
                                                    "onboard-choice onboard-choice-active"
                                                } else {
                                                    "onboard-choice"
                                                }
                                            }
                                            on:click=move |_| {
                                                cadence.set(StudyCadence::Daily);
                                                session_minutes.set(30);
                                            }
                                        >
                                            "Daily"
                                        </button>
                                        <button
                                            type="button"
                                            data-testid="cadence-weekly"
                                            class=move || {
                                                if cadence.get() == StudyCadence::Weekly {
                                                    "onboard-choice onboard-choice-active"
                                                } else {
                                                    "onboard-choice"
                                                }
                                            }
                                            on:click=move |_| {
                                                cadence.set(StudyCadence::Weekly);
                                                if session_minutes.get_untracked() < 30 {
                                                    session_minutes.set(120);
                                                }
                                            }
                                        >
                                            "Weekly"
                                        </button>
                                    </div>

                                    {move || match cadence.get() {
                                        StudyCadence::Daily => view! {
                                            <div class="chip-row">
                                                {daily_lengths
                                                    .into_iter()
                                                    .map(|(mins, label)| view! {
                                                        <button
                                                            type="button"
                                                            data-testid=format!("length-{mins}")
                                                            class=move || if session_minutes.get() == mins { "onboard-chip onboard-chip-active" } else { "onboard-chip" }
                                                            on:click=move |_| session_minutes.set(mins)
                                                        >
                                                            {label}
                                                        </button>
                                                    })
                                                    .collect_view()}
                                            </div>
                                        }.into_any(),
                                        StudyCadence::Weekly => view! {
                                            <div class="onboard-weekly-box">
                                                <span class="onboard-sub-label">"SESSIONS PER WEEK"</span>
                                                <div class="chip-row">
                                                    {[1u8, 2, 3, 4, 5]
                                                        .into_iter()
                                                        .map(|n| view! {
                                                            <button
                                                                type="button"
                                                                data-testid=format!("spw-{n}")
                                                                class=move || if sessions_per_week.get() == n { "onboard-chip onboard-chip-active" } else { "onboard-chip" }
                                                                on:click=move |_| sessions_per_week.set(n)
                                                            >
                                                                {format!("{n}/wk")}
                                                            </button>
                                                        })
                                                        .collect_view()}
                                                </div>
                                                <span class="onboard-sub-label">"PREFERRED DAYS"</span>
                                                <div class="chip-row">
                                                    {week_days
                                                        .into_iter()
                                                        .map(|d| {
                                                            let ds = d.to_string();
                                                            let ds_click = ds.clone();
                                                            let ds_cls = ds.clone();
                                                            view! {
                                                                <button
                                                                    type="button"
                                                                    class=move || if selected_days.get().contains(&ds_cls) { "onboard-chip onboard-chip-active" } else { "onboard-chip" }
                                                                    on:click=move |_| {
                                                                        let target = ds_click.clone();
                                                                        selected_days.update(|list| {
                                                                            if let Some(pos) = list.iter().position(|x| x == &target) {
                                                                                list.remove(pos);
                                                                            } else {
                                                                                list.push(target);
                                                                            }
                                                                        });
                                                                    }
                                                                >
                                                                    {d}
                                                                </button>
                                                            }
                                                        })
                                                        .collect_view()}
                                                </div>
                                                <span class="onboard-sub-label">"SESSION LENGTH (THEORY + PRACTICAL)"</span>
                                                <div class="chip-row">
                                                    {weekly_lengths
                                                        .into_iter()
                                                        .map(|(mins, label)| view! {
                                                            <button
                                                                type="button"
                                                                data-testid=format!("length-{mins}")
                                                                class=move || if session_minutes.get() == mins { "onboard-chip onboard-chip-active" } else { "onboard-chip" }
                                                                on:click=move |_| session_minutes.set(mins)
                                                            >
                                                                {label}
                                                            </button>
                                                        })
                                                        .collect_view()}
                                                </div>
                                            </div>
                                        }.into_any(),
                                    }}

                                    <p class="schedule-split-badge" data-testid="schedule-split-preview">
                                        {move || schedule.get().summary_label()}
                                    </p>
                                </div>
                            </main>

                            <footer class="lesson-footer">
                                <button
                                    type="button"
                                    class="btn btn-amber lesson-check-btn"
                                    data-testid="new-course-build"
                                    disabled=topic_empty
                                    on:click=on_intake_next
                                >
                                    "REFINE WITH PIP"
                                </button>
                            </footer>
                        </>
                    }.into_any()
                }
                OnboardStep::Refine => {
                    view! {
                        <>
                            <main class="onboard-main" data-testid="onboard-refine">
                                {move || {
                                    if refine_loading.get() {
                                        return view! {
                                            <div class="lesson-prompt-row">
                                                <div class="lesson-pip-wrap">
                                                    <Pip state=pip_state.read_only() trigger=pip_trigger />
                                                </div>
                                                <div class="lesson-bubble">
                                                    <p class="lesson-bubble-text">"Pip is analysing your topic with your live AI provider..."</p>
                                                </div>
                                            </div>
                                        }.into_any();
                                    }
                                    if let Some(err) = refine_error.get() {
                                        return view! {
                                            <div class="practical-feedback practical-feedback-warn" data-testid="refine-error">
                                                <p class="lab-title">"Could not refine topic with AI"</p>
                                                <p>{err}</p>
                                                <div class="practical-actions">
                                                    <button type="button" class="btn btn-amber" on:click=move |_| call_real_refine()>
                                                        "Retry"
                                                    </button>
                                                    <a href="/settings/ai" class="btn btn-ghost">
                                                        "AI Settings"
                                                    </a>
                                                </div>
                                            </div>
                                        }.into_any();
                                    }
                                    let Some(cur) = refined.get() else {
                                        return ().into_any();
                                    };
                                    view! {
                                        <div class="lesson-prompt-row">
                                            <div class="lesson-pip-wrap">
                                                <Pip state=pip_state.read_only() trigger=pip_trigger />
                                            </div>
                                            <div class="lesson-bubble">
                                                <p class="lesson-bubble-text">{cur.clarifying_question}</p>
                                            </div>
                                        </div>

                                        <div class="refine-plan-card">
                                            <div class="me-goal-head">
                                                <span class="onboard-label">"STEP 2 OF 5 · REFINED PLAN"</span>
                                                <span class="pill-badge pill-green">{cur.provider_used}</span>
                                            </div>
                                            <p class="refine-plan-title" data-testid="refined-title">{cur.refined_title}</p>
                                            <p class="refine-plan-summary" data-testid="refined-summary">{cur.summary}</p>
                                            {(!refinement_notes.get().is_empty()).then(|| view! {
                                                <div class="chip-row">
                                                    {refinement_notes.get().into_iter().map(|n| view! {
                                                        <span class="pill-badge pill-amber">{n}</span>
                                                    }).collect_view()}
                                                </div>
                                            })}
                                        </div>

                                        <div class="onboard-group">
                                            <span class="onboard-label">"STEER THE FOCUS (OPTIONAL)"</span>
                                            <div class="chip-row">
                                                {cur.focus_chips
                                                    .into_iter()
                                                    .map(|chip| {
                                                        let chip_click = chip.clone();
                                                        view! {
                                                            <button
                                                                type="button"
                                                                class="onboard-chip"
                                                                on:click=move |_| {
                                                                    let c = chip_click.clone();
                                                                    refinement_notes.update(|list| {
                                                                        if !list.contains(&c) {
                                                                            list.push(c);
                                                                        }
                                                                    });
                                                                    call_real_refine();
                                                                }
                                                            >
                                                                {chip}
                                                            </button>
                                                        }
                                                    })
                                                    .collect_view()}
                                            </div>
                                        </div>

                                        <div class="onboard-group">
                                            <label class="onboard-label" for="refine-input">"OR TELL PIP WHAT TO ADJUST"</label>
                                            <div class="refine-input-row">
                                                <input
                                                    id="refine-input"
                                                    type="text"
                                                    class="ta-input"
                                                    data-testid="refine-input"
                                                    placeholder="e.g. focus on causes, skip basics..."
                                                    prop:value=move || refine_input.get()
                                                    on:input=move |ev| refine_input.set(event_target_value(&ev))
                                                />
                                                <button
                                                    type="button"
                                                    class="btn btn-teal refine-apply-btn"
                                                    data-testid="refine-apply"
                                                    on:click=on_add_refine_note
                                                >
                                                    "REFINE"
                                                </button>
                                            </div>
                                        </div>
                                    }.into_any()
                                }}
                            </main>

                            <footer class="lesson-footer">
                                <button
                                    type="button"
                                    class="btn btn-amber lesson-check-btn"
                                    data-testid="refine-continue"
                                    disabled=move || refined.get().is_none() || refine_loading.get()
                                    on:click=on_refine_next
                                >
                                    "LOOKS GOOD — PLACEMENT QUIZ"
                                </button>
                            </footer>
                        </>
                    }.into_any()
                }
                OnboardStep::Placement => {
                    let Some(cur) = refined.get() else {
                        return view! {
                            <main class="onboard-main">
                                <p>"Please complete step 2 first."</p>
                            </main>
                        }.into_any();
                    };
                    view! {
                        <>
                            <main class="onboard-main" data-testid="onboard-placement">
                                <div class="lesson-prompt-row">
                                    <div class="lesson-pip-wrap">
                                        <Pip state=pip_state.read_only() trigger=pip_trigger />
                                    </div>
                                    <div class="lesson-bubble">
                                        <p class="lesson-bubble-text">"Quick check so I pitch Unit 1 right at your level."</p>
                                    </div>
                                </div>

                                <div class="onboard-group">
                                    <span class="onboard-label">"STEP 3 OF 5 · YOUR STARTING LEVEL"</span>
                                    <div class="onboard-grid-3">
                                        {levels
                                            .into_iter()
                                            .map(|lv| {
                                                let selected = move || level.get() == lv;
                                                view! {
                                                    <button
                                                        type="button"
                                                        aria-pressed=move || selected().to_string()
                                                        class=move || {
                                                            if selected() {
                                                                "onboard-choice onboard-choice-active"
                                                            } else {
                                                                "onboard-choice"
                                                            }
                                                        }
                                                        on:click=move |_| level.set(lv)
                                                    >
                                                        {lv}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>

                                <div class="onboard-group">
                                    <span class="onboard-label">"QUICK DIAGNOSTIC"</span>
                                    <p class="onboard-diag-question">{cur.diagnostic_question}</p>
                                    <div class="onboard-diag-list">
                                        {cur.diagnostic_options
                                            .into_iter()
                                            .enumerate()
                                            .map(|(idx, opt)| {
                                                let selected = move || diagnostic_choice.get() == Some(idx);
                                                view! {
                                                    <button
                                                        type="button"
                                                        data-testid=format!("placement-option-{idx}")
                                                        aria-pressed=move || selected().to_string()
                                                        class=move || {
                                                            if selected() {
                                                                "onboard-choice onboard-diag-opt onboard-choice-active"
                                                            } else {
                                                                "onboard-choice onboard-diag-opt"
                                                            }
                                                        }
                                                        on:click=move |_| diagnostic_choice.set(Some(idx))
                                                    >
                                                        {opt}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            </main>

                            <footer class="lesson-footer onboard-footer-stack">
                                <button
                                    type="button"
                                    class="btn btn-amber lesson-check-btn"
                                    data-testid="placement-continue"
                                    on:click=on_placement_next
                                >
                                    "BUILD UNIT 1"
                                </button>
                                <button
                                    type="button"
                                    class="onboard-skip-btn"
                                    data-testid="placement-skip"
                                    on:click=on_placement_skip
                                >
                                    "Skip placement (start at Beginner)"
                                </button>
                            </footer>
                        </>
                    }.into_any()
                }
                OnboardStep::Building => {
                    let inspectors = required_inspectors_for_topic(&topic.get_untracked());
                    let nav = navigate.clone();
                    let sched = schedule.get_untracked();
                    let on_to_kit = move |_| {
                        if let Some(c) = built_course.get_untracked() {
                            save_course_draft(&CustomCourseDraft {
                                slug: c.id.clone(),
                                title: c.title.clone(),
                                summary: refined
                                    .get_untracked()
                                    .map(|r| r.summary)
                                    .unwrap_or_default(),
                                level: c.level.clone(),
                                daily_goal: format!("{} min", sched.session_minutes),
                                schedule: Some(sched.clone()),
                            });
                            let cid = c.id.clone();
                            catalog.update(|cat| cat.upsert_and_activate(c));
                            nav(&format!("/kit/{cid}"), Default::default());
                        }
                    };
                    view! {
                        <>
                            <main class="onboard-main" data-testid="onboard-building">
                                <div class="lesson-prompt-row">
                                    <div class="lesson-pip-wrap">
                                        <Pip state=pip_state.read_only() trigger=pip_trigger />
                                    </div>
                                    <div class="lesson-bubble">
                                        <p class="lesson-bubble-text" data-testid="build-status-detail">
                                            {move || build_detail.get()}
                                        </p>
                                    </div>
                                </div>

                                <div class="me-goal-card">
                                    <div class="me-goal-head">
                                        <span class="onboard-label">
                                            {move || format!("STAGE: {}", build_stage.get().replace('_', " ").to_uppercase())}
                                        </span>
                                        <span class="pill-badge pill-amber">
                                            {move || format!("{}%", build_pct.get())}
                                        </span>
                                    </div>
                                    <div class="progress">
                                        <div
                                            class="progress-fill"
                                            style=move || format!("width: {}%", build_pct.get())
                                        ></div>
                                    </div>
                                    <p class="onboard-note">
                                        "Lore checks sources, teaching examples and common mistakes before drafting the outline. Research can take up to 10 minutes. The first unit opens as soon as it’s ready."
                                    </p>
                                </div>

                                {move || built_course.get().map(|course|view!{
                                    <section class="course-outline" data-testid="course-outline">
                                        <h2>"What you’ll learn"</h2>
                                        <p>{format!("{} units · {} lessons",course.units.len(),course.units.iter().map(|u|u.lessons.len()).sum::<usize>())}</p>
                                        {course.units.into_iter().enumerate().map(|(i,u)|view!{
                                            <details open={i==0}>
                                                <summary>{format!("{}  {}",i+1,u.title)}</summary>
                                                <p>{u.summary}</p>
                                                <ol>{u.lessons.into_iter().map(|l|view!{<li>{l.title}</li>}).collect_view()}</ol>
                                            </details>
                                        }).collect_view()}
                                    </section>
                                })}
                                {move || build_error.get().map(|err| view! {
                                    <div class="practical-feedback practical-feedback-warn" data-testid="build-error">
                                        <p class="lab-title">"Course generation stopped"</p>
                                        <p>{err}</p>
                                        <div class="practical-actions">
                                            <button type="button" class="btn btn-amber" on:click=move |_| start_real_build()>
                                                "Retry generation"
                                            </button>
                                            <a href="/settings/ai" class="btn btn-ghost">
                                                "AI Settings"
                                            </a>
                                        </div>
                                    </div>
                                })}

                                {move || (!inspectors.is_empty()).then(|| view! {
                                    <span class="onboard-label">"FILE-FORMAT READERS (VETTED REGISTRY)"</span>
                                    <div class="onboard-stage-list" data-testid="onboard-inspectors">
                                        {inspectors
                                            .clone()
                                            .into_iter()
                                            .map(|sp| view! {
                                                <div class="onboard-stage-row">
                                                    <div class="kit-copy">
                                                        <p class="kit-title">{format!(".{} — {}", sp.extension, sp.reader_plugin)}</p>
                                                        <p class="kit-sub">{sp.description}</p>
                                                    </div>
                                                    <span class="pill-badge pill-green">"Vetted"</span>
                                                </div>
                                            })
                                            .collect_view()}
                                    </div>
                                })}
                            </main>

                            <footer class="lesson-footer">
                                <button
                                    type="button"
                                    class="btn btn-amber lesson-check-btn"
                                    data-testid="onboard-to-kit"
                                    disabled=move || build_status.get() != "unit1_ready"
                                    on:click=on_to_kit
                                >
                                    {move || if build_status.get() == "unit1_ready" {
                                        "CONTINUE TO YOUR KIT"
                                    } else {
                                        "BUILDING UNIT 1..."
                                    }}
                                </button>
                            </footer>
                        </>
                    }.into_any()
                }
            }}
        </div>
    }
}

/// Your kit (`lore-03-your-kit.png`, Step 5 of 5). Never invents fake courses!
#[component]
pub fn YourKitPage() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    let catalog = use_course_catalog();
    let srs_deck = use_srs_deck();
    let course_id = params
        .get_untracked()
        .get("course_id")
        .map(|s| s.to_string())
        .unwrap_or_else(|| "wireshark".to_string());

    let draft = load_course_draft().filter(|d| d.slug == course_id);
    let existing_course = catalog
        .get_untracked()
        .courses
        .into_iter()
        .find(|c| c.id == course_id);
    let custom_title = existing_course
        .as_ref()
        .map(|c| c.title.as_str())
        .or_else(|| draft.as_ref().map(|d| d.title.as_str()));

    let platform = current_platform();
    let items = existing_course
        .as_ref()
        .filter(|c| !c.kit_items.is_empty())
        .map(|c| c.kit_items.clone())
        .unwrap_or_else(|| kit_items_for_course(&course_id, custom_title));
    let total = items.len();
    let ticked = RwSignal::new({
        let mut s = BTreeSet::new();
        if let Some(npcap) = items.iter().find(|i| i.id == "kit-npcap") {
            s.insert(npcap.id.clone());
        } else if total == 1 {
            s.insert(items[0].id.clone());
        }
        s
    });
    let pip_state = RwSignal::new(PipState::Idle);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    let subtitle = match course_id.as_str() {
        "rust-ownership" => "Rust: ownership & borrowing".to_string(),
        "japanese" => "Japanese basics (A1)".to_string(),
        "wireshark" => "Wireshark: packet analysis".to_string(),
        _ => custom_title
            .map(str::to_string)
            .unwrap_or_else(|| course_id.replace('-', " ")),
    };

    let start_course_id = course_id.clone();
    let on_start_course = move |_| {
        if start_course_id == "japanese" || start_course_id == "jp-basics" {
            let jp = lore_core::course();
            seed_deck_for_course(&srs_deck, &jp);
            catalog.update(|c| c.upsert_and_activate(jp));
        } else if catalog
            .get_untracked()
            .courses
            .iter()
            .any(|c| c.id == start_course_id)
        {
            catalog.update(|c| c.active_course_id = start_course_id.clone());
        }
        navigate("/", Default::default());
    };

    let needed: Vec<_> = items
        .iter()
        .filter(|i| i.category == KitCategory::NeededFree)
        .cloned()
        .collect();
    let recommended: Vec<_> = items
        .iter()
        .filter(|i| i.category == KitCategory::RecommendedPaid)
        .cloned()
        .collect();

    let render_card = move |item: lore_core::KitItem| {
        let id_check = item.id.clone();
        let id_toggle = item.id.clone();
        let is_paid = item.category == KitCategory::RecommendedPaid;
        let action = visible_download_action(&item, platform);

        let action_view = match action {
            Some(DownloadAction::Direct(url)) => view! {
                <a
                    href=url
                    target="_blank"
                    rel="noopener noreferrer"
                    class="kit-action-btn kit-action-teal"
                    aria-label=format!("Download {}", item.name)
                >
                    <Icon icon=icondata::LuDownload />
                </a>
            }
            .into_any(),
            Some(DownloadAction::SendToPc { note }) => view! {
                <span class="pill-badge pill-amber" title=note>"Send to PC"</span>
            }
            .into_any(),
            Some(DownloadAction::ExternalLink(url)) => view! {
                <a
                    href=url
                    target="_blank"
                    rel="noopener noreferrer"
                    class="kit-action-btn kit-action-ghost"
                    aria-label=format!("Open {}", item.name)
                >
                    <Icon icon=icondata::LuExternalLink />
                </a>
            }
            .into_any(),
            None => view! { <span class="pill-badge pill-neutral">"Included"</span> }.into_any(),
        };

        view! {
            <div class="kit-card" data-testid="kit-card">
                <button
                    type="button"
                    class=move || {
                        if ticked.get().contains(&id_check) {
                            "kit-check kit-check-on"
                        } else {
                            "kit-check"
                        }
                    }
                    aria-label=format!("Toggle {}", item.name)
                    on:click=move |_| {
                        ticked.update(|set| {
                            if set.contains(&id_toggle) {
                                set.remove(&id_toggle);
                            } else {
                                set.insert(id_toggle.clone());
                            }
                        });
                    }
                >
                    {move || ticked.get().contains(&item.id).then(|| view! {
                        <Icon icon=icondata::LuCheck />
                    })}
                </button>

                <div class="kit-copy">
                    <p class="kit-title">{item.name}</p>
                    <p class="kit-sub">{item.subtitle}</p>
                    <p class=if is_paid { "kit-note kit-note-amber" } else { "kit-note kit-note-green" }>
                        {(!is_paid).then(|| view! { <Icon icon=icondata::LuShieldCheck /> })}
                        <span>{item.status_note}</span>
                    </p>
                </div>

                {action_view}
            </div>
        }
    };

    view! {
        <div class="lesson-app" data-testid="your-kit-page">
            <header class="kit-header">
                <a href="/new-course" class="lesson-close" aria-label="Back">
                    <Icon icon=icondata::LuChevronLeft />
                </a>
                <div class="kit-header-copy">
                    <h1 class="kit-header-title">"Your kit"</h1>
                    <p class="kit-header-sub" data-testid="kit-subtitle">{subtitle}</p>
                </div>
                <span class="course-chip">
                    <Icon icon=icondata::LuMonitor />
                    {format!(" {}", platform.label())}
                </span>
            </header>

            <main class="onboard-main">
                <div class="lesson-prompt-row">
                    <div class="lesson-pip-wrap">
                        <Pip state=pip_state.read_only() trigger=pip_trigger />
                    </div>
                    <div class="lesson-bubble">
                        <p class="lesson-bubble-text">
                            "Grab these if you'd like — then jump straight into Unit 1 while the remaining units finish building in the background."
                        </p>
                    </div>
                </div>

                <p class="section-eyebrow">"NEEDED · FREE"</p>
                <div class="kit-list">
                    {needed.into_iter().map(render_card).collect_view()}
                </div>

                {(!recommended.is_empty()).then(|| view! {
                    <p class="section-eyebrow">"RECOMMENDED · OPTIONAL"</p>
                    <div class="kit-list">
                        {recommended.into_iter().map(render_card).collect_view()}
                    </div>
                })}

                <div class="kit-safety">
                    <span class="kit-safety-icon"><Icon icon=icondata::LuShield /></span>
                    <p>"These links go to each vendor's own site. Lore does not check the files you download. Paid items have no affiliate tags."</p>
                </div>
            </main>

            <footer class="lesson-footer">
                <p class="kit-counter" data-testid="kit-counter">
                    {move || format!("{} of {total} ticked · you can change this later", ticked.get().len())}
                </p>
                <button
                    type="button"
                    class="btn btn-amber lesson-check-btn"
                    data-testid="kit-start-course"
                    on:click=on_start_course
                >
                    "START COURSE"
                </button>
            </footer>
        </div>
    }
}
