//! Lesson player (Phase 2 + v8 teach-first 3-stage upgrade, LORE-BUILD.md §12-§14).
//!
//! 3-stage state machine:
//! 1. `Teach`      — theory card, worked example, key points, timestamped video clip (before any quiz!)
//! 2. `InProgress` / `Feedback` — retrieval-first questions with green/coral feedback sheets
//! 3. `Practical`  — hands-on build/filter/application task with Pip Spyglass & server compiler check
//! 4. `Complete`   — celebration (rotating sunburst, 24-piece confetti, spring Pip,
//!    animated XP count-up, staggered stat tiles, streak ignition card)
//!
//! Wrapped standalone (no `AppShell`) matching `lore-04-lesson.png` / `lore-05-lesson-complete.png`.

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use lore_core::{
    Answer, Exercise, PracticalFeedback, PracticalSubmission, TeachCard,
    cards_for_completed_lesson, grade, is_japanese_course,
};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;

use crate::components::exercises::ExerciseView;
use crate::components::{Icon, Pip, PipCodeInspector, PipHelpDrawer, PipState, PipTrigger};
use crate::state::{
    lore_fetch_json, now_unix_secs, resolve_api_url, use_course_catalog, use_game_state,
    use_srs_deck, use_storage_settings,
};

#[wasm_bindgen(inline_js = "
let cueContext;
let sessionMute;
export function quiz_muted() {
    if (sessionMute !== undefined) return sessionMute;
    try { return localStorage.getItem('lore.quiz.muted') === '1'; } catch { return false; }
}
export function quiz_set_muted(value) {
    try {
        localStorage.setItem('lore.quiz.muted',value ? '1' : '0');
        sessionMute = undefined;
    } catch { sessionMute = value; }
    if (value) quiz_stop();
}
export function quiz_stop() {
    const active = cueContext;
    cueContext = undefined;
    try { active?.close().catch(()=>{}); } catch {}
}
export function quiz_cue(correct) {
    if (quiz_muted()) return;
    try {
        const c = cueContext ??= new AudioContext();
        if (c.state === 'suspended') c.resume().catch(()=>{});
        const start=c.currentTime;
        const notes=correct ? [523.25,659.25,783.99] : [392,311.13];
        notes.forEach((hz,i)=>{
            const osc=c.createOscillator(), gain=c.createGain();
            const t=start+i*(correct ? .062 : .09);
            osc.type='sine';
            osc.frequency.value=hz;
            gain.gain.setValueAtTime(0,t);
            gain.gain.linearRampToValueAtTime(correct ? .075 : .055,t+.009);
            gain.gain.exponentialRampToValueAtTime(.0001,t+.22);
            osc.connect(gain).connect(c.destination);
            osc.start(t);
            osc.stop(t+.23);
        });
    } catch { /* Audio is optional. Visual feedback remains available. */ }
}
// Short rising brass-like call, then a held chord. Synthesised, so it works offline.
export function quiz_fanfare() {
    if (quiz_muted()) return;
    try {
        const c = cueContext ??= new AudioContext();
        if (c.state === 'suspended') c.resume().catch(()=>{});
        const out=c.createBiquadFilter();
        out.type='lowpass';
        out.frequency.value=3200;
        out.connect(c.destination);
        const play=(hz,at,length,level)=>{
            const t=c.currentTime+.05+at;
            for (const [type,detune,share] of [['triangle',0,1],['sawtooth',6,.28]]) {
                const osc=c.createOscillator(), gain=c.createGain();
                osc.type=type;
                osc.frequency.value=hz;
                osc.detune.value=detune;
                gain.gain.setValueAtTime(0,t);
                gain.gain.linearRampToValueAtTime(level*share,t+.02);
                gain.gain.setValueAtTime(level*share*.8,t+length*.6);
                gain.gain.exponentialRampToValueAtTime(.0001,t+length);
                osc.connect(gain).connect(out);
                osc.start(t);
                osc.stop(t+length+.02);
            }
        };
        [[392,0],[523.25,.13],[659.25,.26]].forEach(([hz,at])=>play(hz,at,.18,.09));
        play(783.99,.39,.34,.1);
        play(659.25,.72,.16,.08);
        [523.25,659.25,783.99,1046.5].forEach(hz=>play(hz,.9,1.3,.055));
        play(130.81,.9,1.3,.09);
    } catch { /* Audio is optional. */ }
}
export function lore_lesson_now_ms() { return Date.now(); }
export function lore_lesson_prefers_reduced_motion() {
    try {
        return window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    } catch (_) {
        return false;
    }
}
export function lore_lesson_timeout(ms, cb) {
    setTimeout(cb, ms);
}
export function lore_lesson_interval(ms, cb) {
    return setInterval(cb, ms);
}
export function lore_lesson_clear_interval(id) {
    clearInterval(id);
}
")]
extern "C" {
    fn quiz_muted() -> bool;
    fn quiz_set_muted(value: bool);
    fn quiz_stop();
    fn quiz_cue(correct: bool);
    fn quiz_fanfare();
    fn lore_lesson_now_ms() -> f64;
    fn lore_lesson_prefers_reduced_motion() -> bool;
    fn lore_lesson_timeout(ms: u32, cb: &Closure<dyn FnMut()>);
    fn lore_lesson_interval(ms: u32, cb: &Closure<dyn FnMut()>) -> i32;
    fn lore_lesson_clear_interval(id: i32);
}

/// Lesson-player screen phase.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    Teach {
        card_idx: usize,
    },
    InProgress,
    Feedback {
        correct: bool,
        explanation: Option<String>,
    },
    Practical,
    Complete {
        xp: u32,
        new_cards: usize,
        correct_count: usize,
        total: usize,
        elapsed_secs: u64,
    },
}

/// Short eyebrow + heading for each exercise type (course-aware copy).
fn exercise_copy(
    ex: &Exercise,
    is_japanese: bool,
) -> (&'static str, &'static str, String, Option<String>) {
    match ex {
        Exercise::MultipleChoice { prompt, .. } => (
            if is_japanese {
                "Choose the meaning"
            } else {
                "Multiple choice"
            },
            "Pick the right answer",
            prompt.text.clone(),
            prompt.sub.clone(),
        ),
        Exercise::TapToBuild { prompt, .. } => (
            "New phrase",
            if is_japanese {
                "Build this in Japanese"
            } else {
                "Build the answer"
            },
            prompt.text.clone(),
            prompt.sub.clone(),
        ),
        Exercise::MatchPairs { prompt, .. } => (
            "Match pairs",
            "Pair each item with its match",
            prompt.text.clone(),
            prompt.sub.clone(),
        ),
        Exercise::FillBlank { prompt, .. } => (
            "Fill the blank",
            "Complete the sentence",
            prompt.text.clone(),
            prompt.sub.clone(),
        ),
        Exercise::TypeAnswer { prompt, .. } => (
            "Type answer",
            if is_japanese {
                "Write this in Japanese"
            } else {
                "Write your answer"
            },
            prompt.text.clone(),
            prompt.sub.clone(),
        ),
        Exercise::ReorderLines { prompt, .. } => (
            "Put in order",
            "Arrange the lines correctly",
            prompt.text.clone(),
            prompt.sub.clone(),
        ),
    }
}

fn format_elapsed(secs: u64) -> String {
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

#[component]
pub fn LessonPlayer() -> impl IntoView {
    let params = use_params_map();
    let lesson_id = params
        .get_untracked()
        .get("lesson_id")
        .map(|s| s.to_string())
        .unwrap_or_default();

    let catalog = use_course_catalog();
    let mode = params.get_untracked().get("mode").map(|s| s.to_string());
    let practice = mode.is_some();
    let missed = mode.as_deref() == Some("missed");
    let game_state = use_game_state();
    let mut origin = vec![];
    let found = if let Some(mode) = mode {
        let course = catalog.get_untracked().active_course();
        let Some((run, keys)) = super::practice::round(&course, &game_state.get_untracked(), &mode)
        else {
            return view!{<div class="practice-result"><h1>{if missed{"No missed questions left"}else{"No questions ready yet"}}</h1>
             <p>{if missed{"You’ve worked through your mistakes."}else{"Finish a lesson in this course or unit to unlock its questions."}}</p>
             <a href="/study" class="btn btn-amber">"Back to Study"</a><a href="/">"Go to Path"</a></div>}.into_any();
        };
        origin = keys;
        Some((course, run))
    } else {
        catalog.get_untracked().find_lesson(&lesson_id)
    };
    let origin = StoredValue::new(origin);

    let Some((found_course, lesson)) = found else {
        return view! {
            <div class="lore-app not-found">
                <p>"Lesson not found."</p>
                <a href="/" class="btn btn-amber">"Back to Path"</a>
            </div>
        }
        .into_any();
    };

    let is_japanese = is_japanese_course(&found_course.id, &found_course.title);
    let beginner = found_course.level.is_empty()
        || found_course.level.to_ascii_lowercase().contains("beginner");
    let intro = beginner
        && found_course
            .units
            .iter()
            .take(2)
            .any(|unit| unit.lessons.iter().any(|l| l.id == lesson.id));
    let course_stored = StoredValue::new(found_course);
    let lesson_id_stored = StoredValue::new(lesson.id.clone());
    let srs_deck = use_srs_deck();
    let storage_settings = use_storage_settings();

    let sources = StoredValue::new(
        lesson
            .teach_cards
            .iter()
            .filter_map(|c| c.evidence.as_ref())
            .flat_map(|e| e.sources.clone())
            .collect::<Vec<_>>(),
    );
    // Languages get one item per page. Code and theory keep the single page.
    let paged = course_stored.with_value(lore_core::is_language_course);
    let call_course = course_stored.with_value(|c| format!("{} {}", c.topic, c.title));
    let teach_cards = StoredValue::new(if paged {
        lore_core::pages(&lesson.teach_cards)
    } else {
        lesson.teach_cards.into_iter().enumerate().collect()
    });
    let teach_count = if paged {
        teach_cards.with_value(Vec::len)
    } else {
        usize::from(teach_cards.with_value(|v| !v.is_empty()))
    };
    let call_course = StoredValue::new(call_course);
    let lesson_goal = StoredValue::new(lesson.objective.clone());
    let exercises = StoredValue::new(lesson.exercises);
    let total = exercises.with_value(|es| es.len());
    let practical = StoredValue::new(lesson.practical);
    let has_practical = practical.with_value(|p| p.is_some());
    let start_ms = StoredValue::new(lore_lesson_now_ms());

    let (resume, right) = if practice {
        (0, 0)
    } else {
        crate::state::checkpoint(&lesson.id, total)
    };
    let initial_phase = if resume > 0 && resume == total && has_practical {
        Phase::Practical
    } else if resume > 0 && resume < total {
        Phase::InProgress
    } else if teach_count > 0 {
        Phase::Teach { card_idx: 0 }
    } else {
        Phase::InProgress
    };

    let index = RwSignal::new(if resume < total { resume } else { 0 });
    let correct_count = RwSignal::new(if resume < total || has_practical {
        right
    } else {
        0
    });
    let phase = RwSignal::new(initial_phase);
    let current_answer = RwSignal::new(None::<Answer>);
    let pip_state = RwSignal::new(PipState::Idle);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    let pip_drawer_open = RwSignal::new(false);

    // Stage 3 Practical state
    let draft_key = format!("lore.practical.v1.{}", lesson.id);
    let practical_code = RwSignal::new(
        crate::state::lore_storage_get(&draft_key)
            .filter(|s| !s.is_empty())
            .or_else(|| practical.with_value(|p| p.as_ref().map(|t| t.starter_code.clone())))
            .unwrap_or_default(),
    );
    let draft_key = StoredValue::new(draft_key);
    let practical_inspecting = RwSignal::new(false);
    let practical_status = RwSignal::new("Ready to inspect".to_string());
    let practical_feedback = RwSignal::new(None::<(bool, String)>);

    let pip_context = Signal::derive(move || match phase.get() {
        Phase::Teach { .. } => teach_cards.with_value(|cards| {
            cards
                .iter()
                .map(|c| {
                    format!(
                        "{} — {} {}",
                        c.1.title,
                        c.1.explanation,
                        c.1.example_code_or_phrase.as_deref().unwrap_or("")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
                .chars()
                .take(2400)
                .collect()
        }),
        Phase::Practical => practical.with_value(|p| {
            p.as_ref()
                .map(|t| format!("Practical task: {} — {}", t.title, t.instructions))
                .unwrap_or_else(|| "Practical task".into())
        }),
        _ => {
            let idx = index.get();
            exercises.with_value(|es| {
                let ex = &es[idx];
                let (_, heading, prompt_text, _) = exercise_copy(ex, is_japanese);
                format!("{heading}: {prompt_text}")
            })
        }
    });

    let finish_lesson = move || {
        if matches!(phase.get_untracked(), Phase::Complete { .. }) {
            return;
        }
        let elapsed_ms = (lore_lesson_now_ms() - start_ms.get_value()).max(0.0);
        let elapsed_secs = (elapsed_ms / 1000.0).round() as u64;
        let cc = correct_count.get_untracked();
        let passed = practical_feedback.with_untracked(|f| matches!(f, Some((true, _))));
        let bonus = if passed { 10 } else { 0 };
        let xp = (cc as u32) * 10 + bonus;
        let accuracy = if total > 0 {
            ((cc as f64 / total as f64) * 100.0).round() as u32
        } else {
            100
        };
        if practice {
            phase.set(Phase::Complete {
                xp: 0,
                new_cards: 0,
                correct_count: cc,
                total,
                elapsed_secs,
            });
            return;
        }
        let lid = lesson_id_stored.get_value();
        let now = now_unix_secs();
        crate::state::save_checkpoint(&lid, 0, 0, total);
        if has_practical {
            draft_key.with_value(|k| crate::state::lore_storage_set(k, ""));
        }
        game_state.update(|gs| {
            gs.record_lesson_completion(&lid, xp, accuracy, now);
        });
        // Automatically unlock flashcards for this completed lesson in Study.
        let new_cards = course_stored.with_value(|c| cards_for_completed_lesson(c, &lid, now));
        let mut added = 0;
        if !new_cards.is_empty() {
            srs_deck.update(|deck| {
                for card in new_cards {
                    if !deck.iter().any(|existing| existing.card_id == card.card_id) {
                        deck.push(card);
                        added += 1;
                    }
                }
            });
        }
        phase.set(Phase::Complete {
            xp,
            new_cards: added,
            correct_count: cc,
            total,
            elapsed_secs,
        });
    };

    let on_typing = Callback::new(move |typing: bool| {
        if matches!(phase.get_untracked(), Phase::InProgress) {
            pip_state.set(if typing {
                PipState::Listening
            } else {
                PipState::Idle
            });
        }
    });

    let muted = RwSignal::new(quiz_muted());
    let on_check = move |_| {
        if !matches!(phase.get_untracked(), Phase::InProgress) {
            return;
        }
        let Some(ans) = current_answer.get_untracked() else {
            return;
        };
        let idx = index.get_untracked();
        let (is_correct, explanation) = exercises.with_value(|es| {
            let ex = &es[idx];
            let exp = match ex {
                Exercise::MultipleChoice { explanation, .. }
                | Exercise::TapToBuild { explanation, .. }
                | Exercise::MatchPairs { explanation, .. }
                | Exercise::FillBlank { explanation, .. }
                | Exercise::TypeAnswer { explanation, .. }
                | Exercise::ReorderLines { explanation, .. } => explanation.clone(),
            };
            (grade(ex, &ans), exp)
        });

        let key = if practice {
            origin.with_value(|items| items[idx].0.clone())
        } else {
            super::practice::key(&lesson_id_stored.get_value(), idx)
        };
        game_state.update(|g| {
            g.exercise_reviews
                .insert(key, (super::practice::now(), is_correct));
        });
        if !muted.get_untracked() {
            quiz_cue(is_correct);
        }
        if is_correct {
            correct_count.update(|c| *c += 1);
            pip_trigger.set(Some(PipTrigger::Correct));
        } else {
            pip_trigger.set(Some(PipTrigger::Wrong));
        }
        pip_state.set(PipState::Idle);
        phase.set(Phase::Feedback {
            correct: is_correct,
            explanation,
        });
    };

    let on_continue = move |_| {
        if !matches!(phase.get_untracked(), Phase::Feedback { .. }) {
            return;
        }
        let next = index.get_untracked() + 1;
        if !practice && (next < total || has_practical) {
            crate::state::save_checkpoint(
                &lesson_id_stored.get_value(),
                next,
                correct_count.get_untracked(),
                total,
            );
        }
        if next >= total {
            if has_practical {
                pip_state.set(PipState::Idle);
                pip_trigger.set(None);
                practical_feedback.set(None);
                phase.set(Phase::Practical);
            } else {
                finish_lesson();
            }
        } else {
            index.set(next);
            current_answer.set(None);
            pip_state.set(PipState::Idle);
            pip_trigger.set(None);
            phase.set(Phase::InProgress);
        }
    };

    let inspect = move |run_only: bool| {
        if practical_inspecting.get_untracked() {
            return;
        }
        let Some(task) = practical.with_value(|p| p.clone()) else {
            return;
        };
        let answer = practical_code.get_untracked();
        let payload = serde_json::to_string(&PracticalSubmission {
            task,
            answer,
            run_only,
        })
        .unwrap_or_default();
        practical_inspecting.set(true);
        practical_status.set(
            if run_only {
                "Running in sandbox…"
            } else {
                "Pip is reviewing your work…"
            }
            .into(),
        );
        practical_feedback.set(None);
        let cb = Closure::once(move |ok: bool, status: u16, body: String| {
            let (passed, msg) =
                if ok && let Ok(review) = serde_json::from_str::<PracticalFeedback>(&body) {
                    (!run_only && review.passed, review.feedback)
                } else {
                    (false, crate::state::extract_api_error(status, &body))
                };
            practical_inspecting.set(false);
            practical_status.set(
                if passed {
                    "Passed"
                } else if run_only {
                    "Run finished"
                } else {
                    "Review your work"
                }
                .into(),
            );
            practical_feedback.set(Some((passed, msg)));
        });
        lore_fetch_json(
            &resolve_api_url("/api/review/practical"),
            "POST",
            &payload,
            375_000,
            &cb,
        );
        cb.forget();
    };

    let is_complete = Memo::new(move |_| matches!(phase.get(), Phase::Complete { .. }));
    let is_feedback = Memo::new(move |_| matches!(phase.get(), Phase::Feedback { .. }));
    let stage_num = Memo::new(move |_| match phase.get() {
        Phase::Teach { .. } => 1u8,
        Phase::Practical => 3u8,
        _ => 2u8,
    });
    let main_mode = Memo::new(move |_| match phase.get() {
        Phase::Teach { card_idx } => (0u8, card_idx),
        Phase::Practical => (2u8, 0),
        _ => (1u8, 0),
    });
    let total_steps = teach_count + total + usize::from(has_practical);
    let progress_pct = Memo::new(move |_| {
        let done = match phase.get() {
            Phase::Teach { card_idx } => card_idx,
            Phase::InProgress => teach_count + index.get(),
            Phase::Feedback { .. } => teach_count + index.get() + 1,
            Phase::Practical => teach_count + total,
            Phase::Complete { .. } => total_steps,
        };
        if total_steps > 0 {
            ((done as f64 / total_steps as f64) * 100.0).round() as u32
        } else {
            0
        }
    });

    view! {
        {move || {
            if is_complete.get() {
                let Phase::Complete {
                    xp,
                    new_cards,
                    correct_count,
                    total,
                    elapsed_secs,
                } = phase.get_untracked()
                else {
                    unreachable!();
                };
                let accuracy = if total > 0 {
                    ((correct_count as f64 / total as f64) * 100.0).round() as u32
                } else {
                    100
                };
                if practice{
                    return view!{<div class="practice-result" data-testid="practice-result">
                        <p class="lesson-eyebrow">"Practice complete"</p>
                        <h1>{format!("{correct_count} of {total} correct")}</h1>
                        <p>{if correct_count==total{"Every answer in this round was correct."}else{"The questions you missed are saved in Study. Try them again when you’re ready."}}</p>
                        <a class="btn btn-amber" href="/study">"Back to Study"</a></div>}.into_any();
                }
                let gs = game_state.get_untracked();
                return view! {
                    <LessonComplete
                        xp=xp
                        accuracy=accuracy
                        elapsed=format_elapsed(elapsed_secs)
                        new_cards=new_cards
                        streak=gs.streak
                        streak_saves=gs.streak_freezes
                    />
                }
                .into_any();
            }

            let show_stages = teach_count > 0 || has_practical;

            view! {
                <div class=if paged {"lesson-app lesson-paged"} else {"lesson-app lesson-code"} data-testid="lesson-player">
                    <header class="lesson-header">
                        <a
                            href=if practice{"/study"}else{"/"}
                            class="lesson-close"
                            aria-label="Exit lesson"
                            data-testid="lesson-close"
                        >
                            <Icon icon=icondata::LuX />
                        </a>
                        <div
                            class="lesson-progress"
                            role="progressbar"
                            aria-valuemin="0"
                            aria-valuemax="100"
                            aria-valuenow=move || progress_pct.get().to_string()
                        >
                            <div
                                class="lesson-progress-fill"
                                style=move || format!("width: {}%", progress_pct.get())
                            ></div>
                        </div>
                        <button class="quiz-audio" type="button" aria-label="Quiz sounds"
                            aria-pressed=move||(!muted.get()).to_string()
                            title=move||if muted.get(){"Enable quiz sounds"}else{"Mute quiz sounds"}
                            on:click=move |_|{let next=!muted.get_untracked();muted.set(next);quiz_set_muted(next);}>
                            {move||view!{<Icon icon=if muted.get(){icondata::LuVolumeX}else{icondata::LuVolume2} />}}
                        </button>
                        <span
                            class="lesson-energy"
                            title="Streak Saves (auto-saves your streak after 24h missed)"
                            data-testid="lesson-streak-saves"
                        >
                            <span class="lesson-energy-icon">
                                <Icon icon=icondata::LuZap />
                            </span>
                            {move || game_state.get().streak_freezes}
                        </span>
                    </header>

                    {show_stages.then(|| view! {
                        <nav class="lesson-stages" aria-label="Lesson stages">
                            {move || {
                                let cur_stage = stage_num.get();
                                let stage1_cls = if cur_stage == 1 {
                                    "stage-pill stage-pill-active"
                                } else if cur_stage > 1 {
                                    "stage-pill stage-pill-done"
                                } else {
                                    "stage-pill"
                                };
                                let stage2_cls = if cur_stage == 2 {
                                    "stage-pill stage-pill-active"
                                } else if cur_stage > 2 {
                                    "stage-pill stage-pill-done"
                                } else {
                                    "stage-pill"
                                };
                                let stage3_cls = if cur_stage == 3 {
                                    "stage-pill stage-pill-active"
                                } else {
                                    "stage-pill"
                                };
                                view! {
                                    {(teach_count > 0).then(|| view! {
                                        <span class=stage1_cls>"1. Learn"</span>
                                    })}
                                    <span class=stage2_cls>
                                        {if teach_count > 0 { "2. Quiz" } else { "1. Quiz" }}
                                    </span>
                                    {has_practical.then(|| view! {
                                        <span class=stage3_cls>
                                            {if teach_count > 0 { "3. Practical" } else { "2. Practical" }}
                                        </span>
                                    })}
                                }
                            }}
                        </nav>
                    })}

                    <main class="lesson-main">
                        {move || match main_mode.get() {
                            (0, page) => {
                                let mut pages=teach_cards.get_value();
                                let count=pages.len();
                                if paged {
                                    pages=pages.into_iter().skip(page).take(1).collect();
                                }
                                let endpoint=resolve_api_url("/api/review/practical");
                                view!{
                                    <article class="lecture" data-testid="lesson-teach" data-run=endpoint data-file=practical.with_value(|p|p.as_ref().map(|t|t.filename.clone()).unwrap_or_default())>
                                        {pages.into_iter().map(|(i,card): (usize,TeachCard)|{
                                            let video_open=RwSignal::new(false);
                                let piped_url = storage_settings.get_untracked().piped_instance_url;
                                let piped_opt = if piped_url.trim().is_empty() {
                                    None
                                } else {
                                    Some(piped_url)
                                };
                                view! {
                                    <section class="teach-stage">
                                        {if i==0 && !paged {view!{
                                            <p class="lesson-eyebrow">{format!("Learn · {count} sections")}</p>
                                            <h1 class="lesson-heading">{card.title.clone()}</h1>
                                            <p class="lecture-goal">{lesson_goal.get_value()}</p>
                                        }.into_any()}else{
                                            view!{<h2 class="lesson-heading">{card.title.clone()}</h2>}.into_any()
                                        }}

                                        {(!card.explanation.is_empty()).then(|| view! {
                                        <div class="lesson-prompt-row">
                                            <button
                                                type="button"
                                                class="lesson-pip-wrap lesson-pip-btn"
                                                data-testid="lesson-tap-pip"
                                                aria-label="Tap Pip for a guided diagram or hint"
                                                on:click=move |_| pip_drawer_open.set(true)
                                            >
                                                <Pip state=pip_state.read_only() trigger=pip_trigger />
                                                <span class="lesson-pip-hint">"Ask Pip"</span>
                                            </button>
                                            <div class="lesson-bubble">
                                                <p class="lesson-bubble-text">{card.explanation.clone()}</p>
                                                <div class="voice-tools" data-text=card.explanation.clone()></div>
                                            </div>
                                        </div>
                                        })}

                                        {card.example_code_or_phrase.clone().map(|ex_block| view! {
                                            <div class="teach-example-card">
                                                <span class="onboard-label">{if card.title.eq_ignore_ascii_case("What the program prints") {"OUTPUT"} else if ex_block.contains("fn main(") {"RUST CODE"} else {"WORKED EXAMPLE"}}</span>
                                                {
                                                    // A phrase page shows the phrase large and its reading small.
                                                    let cut = if paged {
                                                        ex_block.find(" (").or_else(|| ex_block.find(" — ")).unwrap_or(ex_block.len())
                                                    } else {
                                                        ex_block.len()
                                                    };
                                                    let (phrase, gloss) = ex_block.split_at(cut);
                                                    view! {
                                                        <pre class="teach-example-pre">{phrase.to_string()}</pre>
                                                        {(!gloss.is_empty()).then(|| view! { <p class="teach-example-gloss">{gloss.trim().to_string()}</p> })}
                                                    }
                                                }
                                                <div class="voice-tools" data-mode="example" data-intro=if intro {"true"}else{"false"} data-level=course_stored.with_value(|c|c.level.clone()) data-text=ex_block data-course=course_stored.with_value(|c|format!("{} {}",c.topic,c.title)) data-lesson=card.title.clone()></div>
                                            </div>
                                        })}

                                        {(!paged || card.example_code_or_phrase.is_none()).then(|| view! {
                                            <super::practice::SaveSection id=super::practice::key(&lesson_id_stored.get_value(),i)/>
                                        })}
                                        {(!card.key_points.is_empty()).then(|| view! {
                                            <div class="teach-points-card">
                                                <span class="onboard-label">"KEY TAKEAWAYS"</span>
                                                <ul class="teach-points-list">
                                                    {card.key_points.into_iter().map(|kp| view! {
                                                        <li>{kp}</li>
                                                    }).collect_view()}
                                                </ul>
                                            </div>
                                        })}

                                        {card.diagram_json.and_then(|s|serde_json::from_str::<lore_core::VisualDiagram>(&s).ok()).map(|diagram|view!{<crate::components::VisualDiagramView diagram=diagram />})}
                                        {card.video.map(|vid| {
                                            let embed = vid.piped_url(piped_opt.as_deref());
                                            let youtube = vid.youtube_url();
                            let source=crate::state::resolve_api_url(&format!("/api/newpipe/{}/clip.mpd",vid.video_id));
                            let start=vid.start_secs;
                            let end=vid.end_secs;
                            let label=if embed.is_some(){"Play Piped"}else{"Play NewPipe"};
                                            let window_label = vid.clip_window_label();
                                            view! {
                                                <div class="teach-video-card" data-testid="lesson-teach-video">
                                                    <div class="teach-video-head">
                                                        <span class="study-tile-icon tint-teal">
                                                            <Icon icon=icondata::LuPlay />
                                                        </span>
                                                        <div class="kit-copy">
                                                            <p class="kit-title">{vid.title}</p>
                                                            <p class="kit-sub">
                                                                {format!("{} · Clip {}", vid.creator, window_label)}
                                                            </p>
                                                        </div>
                                                    </div>
                                                    <p class="teach-video-why">{vid.why_relevant}</p>

                                                    <div class="teach-video-actions">
                                                        <button
                                                            type="button"
                                                            class="btn btn-teal"
                                                            data-testid="teach-video-toggle"
                                                            on:click=move |_| video_open.update(|v| *v = !*v)
                                                        >
                                                            {move || if video_open.get() { "Hide clip" } else { label }}
                                                        </button>
                                                        <a
                                                            href=youtube
                                                            target="_blank"
                                                            rel="noopener noreferrer"
                                                            class="btn btn-ghost"
                                                        >
                                                            "YouTube ↗"
                                                        </a>
                                                    </div>

                                                    {move || video_open.get().then(|| view! {
                                                        <div class="teach-video-frame-wrap">
                                                            {if let Some(url)=embed.clone(){view!{
                                             <iframe class="teach-video-frame" src=url title="Piped video" allowfullscreen=true></iframe>
                                         }.into_any()}else{view!{
                                             <video class="teach-video-frame lore-newpipe" data-manifest=source.clone() data-start=start data-end=end
                                                 aria-label="NewPipe video" controls=true playsinline=true></video>
                                         }.into_any()}}
                                                        </div>
                                                    })}

                                                    {(!vid.notes.is_empty()).then(|| view! {
                                                        <ul class="teach-video-notes">
                                                            {vid.notes.into_iter().map(|n| view! {
                                                                <li>{n}</li>
                                                            }).collect_view()}
                                                        </ul>
                                                    })}
                                                </div>
                                            }
                                        })}
                                    </section>
                                }
                                }).collect_view()}
                                    </article>
                                }.into_any()
                            }
                            (2, _) => {
                                let task = practical
                                    .with_value(|p| p.clone())
                                    .expect("practical task present");
                                let fname = Signal::stored(task.filename.clone());
                                let lines_sig = Signal::derive(move || {
                                    practical_code
                                        .get()
                                        .lines()
                                        .map(str::to_string)
                                        .collect::<Vec<_>>()
                                });
                                view! {
                                    <div class="practical-stage" data-testid="lesson-practical">
                                        <p class="lesson-eyebrow">"Stage 3 · Hands-on practical"</p>
                                        <h1 class="lesson-heading">{task.title.clone()}</h1>
                                        <p class="practical-instructions">{task.instructions.clone()}</p>

                                        <PipCodeInspector
                                            active=practical_inspecting.read_only().into()
                                            filename=fname
                                            lines=lines_sig
                                            status_text=practical_status.read_only().into()
                                        />

                                        <label class="onboard-label" for="practical-editor">
                                            {format!("YOUR SOLUTION ({})", task.filename)}
                                        </label>
                                        <textarea
                                            id="practical-editor"
                                            class="practical-editor"
                                            data-testid="practical-editor"
                                            rows="5"
                                            autocapitalize="off"
                                            spellcheck="false"
                                            prop:value=move || practical_code.get()
                                            disabled=move || practical_inspecting.get() on:input=move |ev| {practical_code.set(event_target_value(&ev));draft_key.with_value(|k|crate::state::lore_storage_set(k,&practical_code.get_untracked()));practical_feedback.set(None); practical_status.set("Ready to inspect".into());}
                                        ></textarea>

                                        <div class="practical-actions">
                                            <button
                                                type="button"
                                                class="btn btn-teal"
                                                data-testid="practical-check"
                                                disabled=move || practical_inspecting.get() on:click=move |_| inspect(false)
                                            >
                                                "Check with Pip"
                                            </button>
                                            {matches!(task.filename.rsplit('.').next(),Some("rs"|"py"|"js"|"c"|"cc"|"cpp"|"cxx")).then(||view!{
                                                <button type="button" class="btn btn-ghost" disabled=move || practical_inspecting.get() on:click=move |_| inspect(true)>"Run"</button>
                                            })}
                                            // `opener` keeps this tab's session, or the new tab asks for the server key.
                                            <a href="/labs" target="_blank" rel="opener" class="btn btn-ghost">
                                                "Terminal"
                                            </a>
                                        </div>

                                        {move || practical_feedback.get().map(|(ok, msg)| view! {
                                            <div
                                                class=if ok {
                                                    "practical-feedback practical-feedback-ok"
                                                } else {
                                                    "practical-feedback practical-feedback-warn"
                                                }
                                                role="status"
                                                data-testid="practical-feedback"
                                            >
                                                {msg}
                                            </div>
                                        })}
                                    </div>
                                }
                                .into_any()
                            }
                            _ => {
                                let idx = index.get();
                                let ex = exercises.with_value(|es| es[idx].clone());
                                let (eyebrow, heading, prompt_text, prompt_sub) =
                                    exercise_copy(&ex, is_japanese);
                                let (prompt_text,program)=match prompt_text.split_once("\n\n"){
                                    Some((q,src)) if src.contains("fn main(")=>(q.to_string(),Some(src.to_string())),
                                    _=>(prompt_text,None)
                                };
                                view! {
                                    {practice.then(||view!{<p class="practice-topic">{origin.with_value(|items|format!("Practice {} / {} · {}",idx+1,total,items[idx].1))}</p>})}
                                    <p class="lesson-eyebrow">{eyebrow}</p>
                                    <h1 class="lesson-heading">{heading}</h1>

                                    <div class="lesson-prompt-row">
                                        <button
                                            type="button"
                                            class="lesson-pip-wrap lesson-pip-btn"
                                            data-testid="lesson-tap-pip"
                                            aria-label="Tap Pip for a guided diagram or hint"
                                            on:click=move |_| pip_drawer_open.set(true)
                                        >
                                            <Pip state=pip_state.read_only() trigger=pip_trigger />
                                            <span class="lesson-pip-hint">"Ask Pip"</span>
                                        </button>
                                        <div class="lesson-bubble">
                                            <p class="lesson-bubble-text">{prompt_text.clone()}</p>
                                            <div class="voice-tools" data-text=prompt_text></div>
                                            {prompt_sub.map(|sub| view! {
                                                <p class="lesson-bubble-sub">{sub}</p>
                                            })}
                                        </div>
                                    </div>

                                    {program.map(|code|view!{<pre class="teach-example-pre quiz-program" data-testid="quiz-program">{code}</pre>})}
                                    <div inert=move || is_feedback.get()>
                                        <ExerciseView
                                            exercise=ex
                                            answer=current_answer
                                            disabled=false
                                            on_typing=on_typing
                                            is_japanese=is_japanese
                                        />
                                    </div>
                                }
                                .into_any()
                            }
                        }}
                    </main>

                    {move || match phase.get() {
                        Phase::Teach { card_idx } => {
                            let is_last = card_idx + 1 >= teach_count;
                            view! {
                                <footer class="lesson-footer">
                                    {(paged && is_last).then(|| view! {
                                        <button type="button" class="btn btn-ghost" data-call=call_course.get_value() data-level=course_stored.with_value(|c| c.level.clone()) data-topic=lesson_goal.get_value()>
                                            "Call Pip and talk it through"
                                        </button>
                                    })}
                                    <button
                                        type="button"
                                        class="btn btn-amber lesson-check-btn"
                                        data-testid="teach-start-quiz"
                                        on:click=move |_| {

                                            if is_last {
                                                phase.set(Phase::InProgress);
                                            } else {
                                                phase.set(Phase::Teach {
                                                    card_idx: card_idx + 1,
                                                });
                                            }
                                        }
                                    >
                                        {if is_last {
                                            "START QUESTIONS"
                                        } else {
                                            "NEXT CONCEPT"
                                        }}
                                    </button>
                                </footer>
                            }
                            .into_any()
                        }
                        Phase::Practical => view! {
                            <footer class="lesson-footer">
                                <button
                                    type="button"
                                    class="btn btn-amber lesson-check-btn"
                                    data-testid="practical-finish"
                                    disabled=move || !practical_feedback.with(|v|matches!(v,Some((true,_))))
                                    on:click=move |_| finish_lesson()
                                >
                                    "COMPLETE LESSON"
                                </button>
                                // The reviewer can be offline or wrong. The quiz is already done.
                                {move || practical_feedback.with(|v| matches!(v, Some((false, _)))).then(|| view! {
                                    <button
                                        type="button"
                                        class="btn btn-ghost"
                                        data-testid="practical-skip"
                                        on:click=move |_| finish_lesson()
                                    >
                                        "Finish without the practical bonus"
                                    </button>
                                })}
                            </footer>
                        }
                        .into_any(),
                        Phase::Feedback {
                            correct,
                            explanation,
                        } => view! {
                            <section
                                class=if correct {
                                    "feedback-sheet feedback-correct"
                                } else {
                                    "feedback-sheet feedback-wrong"
                                }
                                role="status"
                                aria-live="polite"
                                data-testid="feedback-sheet"
                                data-correct=correct.to_string()
                            >
                                <div class="feedback-head">
                                    <span class="feedback-icon-circle" aria-hidden="true">
                                        {if correct {
                                            view! { <Icon icon=icondata::LuCheck /> }.into_any()
                                        } else {
                                            view! { <Icon icon=icondata::LuX /> }.into_any()
                                        }}
                                    </span>
                                    <h2 class="feedback-title">
                                        {if correct { "Correct!" } else { "Not quite" }}
                                    </h2>
                                    {(correct && !practice).then(|| view! {
                                        <span class="feedback-xp">"+10 XP"</span>
                                    })}
                                </div>

                                {explanation.map(|text| view! {
                                    <p class="feedback-explanation">{text}</p>
                                })}

                                {if sources.with_value(|s| s.is_empty()) {
                                    view! {
                                        <p class="feedback-report-note" data-testid="feedback-unsourced">
                                            "Written with AI help. Check important facts."
                                        </p>
                                    }.into_any()
                                } else {
                                    view! {
                                        <details class="feedback-report-note" data-testid="feedback-sources">
                                            <summary>"Sources matched in this lesson"</summary>
                                            {sources.get_value().into_iter().map(|(url, quote)| view! {
                                                <p>
                                                    <a href=url target="_blank" rel="noopener noreferrer">{quote}</a>
                                                </p>
                                            }).collect_view()}
                                        </details>
                                    }.into_any()
                                }}

                                <button
                                    type="button"
                                    class=if correct {
                                        "btn btn-correct lesson-check-btn"
                                    } else {
                                        "btn btn-wrong lesson-check-btn"
                                    }
                                    data-testid="feedback-continue"
                                    on:click=on_continue
                                >
                                    "CONTINUE"
                                </button>
                            </section>
                        }
                        .into_any(),
                        _ => view! {
                            <footer class="lesson-footer">
                                <button
                                    type="button"
                                    class="btn btn-amber lesson-check-btn"
                                    data-testid="lesson-check"
                                    disabled=move || current_answer.get().is_none()
                                    on:click=on_check
                                >
                                    "CHECK"
                                </button>
                            </footer>
                        }
                        .into_any(),
                    }}
                    <PipHelpDrawer open=pip_drawer_open context_label=pip_context is_active_quiz=Signal::derive(move || matches!(phase.get(),Phase::InProgress)) />
                </div>
            }
            .into_any()
        }}
    }
    .into_any()
}

/// Lesson Complete celebration screen (`lore-05-lesson-complete.png` + v8 motion).
#[component]
fn LessonComplete(
    xp: u32,
    accuracy: u32,
    elapsed: String,
    new_cards: usize,
    streak: u32,
    streak_saves: u32,
) -> impl IntoView {
    let pip_state = RwSignal::new(PipState::Complete);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    let reduced = lore_lesson_prefers_reduced_motion();
    quiz_fanfare();
    on_cleanup(quiz_stop);
    let display_xp = RwSignal::new(if reduced { xp } else { 0 });

    if !reduced && xp > 0 {
        let step = (xp / 18).max(1);
        let interval_id = StoredValue::new(0i32);
        let tick = Closure::new(move || {
            let mut finished = false;
            display_xp.update(|v| {
                if *v + step >= xp {
                    *v = xp;
                    finished = true;
                } else {
                    *v += step;
                }
            });
            if finished {
                lore_lesson_clear_interval(interval_id.get_value());
            }
        });
        let id = lore_lesson_interval(28, &tick);
        interval_id.set_value(id);
        on_cleanup(move || lore_lesson_clear_interval(id));
        // Keep the callback alive only as long as this completion screen.
        let _callback = StoredValue::new_local(tick);
    }

    // 24 confetti pieces in Lore palette (reduced-motion safe).
    let pieces = [
        ("left: 4%; top: 18px; background: #FFB020;", false),
        ("left: 12%; top: 42px; background: #FF5A5F;", true),
        ("left: 20%; top: 10px; background: #14B8A6;", false),
        ("left: 30%; top: 28px; background: #7C5CFF;", true),
        ("left: 42%; top: 6px; background: #3CBF5A;", false),
        ("left: 55%; top: 12px; background: #FF7A45;", true),
        ("left: 66%; top: 4px; background: #3B82F6;", false),
        ("left: 76%; top: 22px; background: #FFB020;", true),
        ("left: 86%; top: 14px; background: #14B8A6;", false),
        ("left: 93%; top: 38px; background: #FF5A5F;", true),
        ("left: 6%; top: 88px; background: #7C5CFF;", false),
        ("left: 16%; top: 108px; background: #3CBF5A;", true),
        ("left: 82%; top: 94px; background: #FF7A45;", false),
        ("left: 90%; top: 112px; background: #3B82F6;", true),
        ("left: 10%; top: 144px; background: #FFB020;", true),
        ("left: 24%; top: 158px; background: #FF5A5F;", false),
        ("left: 72%; top: 150px; background: #14B8A6;", false),
        ("left: 86%; top: 156px; background: #7C5CFF;", true),
        ("left: 34%; top: 164px; background: #3CBF5A;", true),
        ("left: 62%; top: 168px; background: #FFB020;", false),
        ("left: 18%; top: 64px; background: #3B82F6;", false),
        ("left: 80%; top: 60px; background: #3CBF5A;", true),
        ("left: 48%; top: 170px; background: #FF7A45;", false),
        ("left: 94%; top: 76px; background: #FFB020;", false),
    ];

    view! {
        <div class="complete-screen" data-testid="lesson-complete">
            <div class="complete-confetti">
                <div class="complete-sunburst" data-testid="complete-sunburst" aria-hidden="true"></div>
                {pieces
                    .into_iter()
                    .enumerate()
                    .map(|(i, (style, is_dot))| {
                        let delay = format!("{style} animation-delay: {}ms;", i * 35);
                        let class = if is_dot {
                            "confetti-piece confetti-dot"
                        } else {
                            "confetti-piece"
                        };
                        view! { <span class=class style=delay aria-hidden="true"></span> }
                    })
                    .collect_view()}
                <div class="complete-pip-pop">
                    <Pip state=pip_state.read_only() trigger=pip_trigger />
                </div>
            </div>

            <h1 class="complete-title complete-pop-1">"Today's lesson complete!"</h1>

            <div class="complete-tiles">
                <div class="stat-tile stat-tile-amber complete-pop-2">
                    <span class="stat-tile-head">"TOTAL XP"</span>
                    <span class="stat-tile-body" data-testid="complete-xp">
                        {move || display_xp.get().to_string()}
                    </span>
                </div>
                <div class="stat-tile stat-tile-green complete-pop-3">
                    <span class="stat-tile-head">"ACCURACY"</span>
                    <span class="stat-tile-body" data-testid="complete-accuracy">
                        {format!("{accuracy}%")}
                    </span>
                </div>
                <div class="stat-tile stat-tile-teal complete-pop-4">
                    <span class="stat-tile-head">"TIME"</span>
                    <span class="stat-tile-body" data-testid="complete-time">{elapsed}</span>
                </div>
            </div>

            <div class="complete-streak-card complete-streak-ignite complete-pop-5">
                <span class="complete-streak-flame" aria-hidden="true">
                    <Icon icon=icondata::LuFlame />
                </span>
                <div>
                    <p class="complete-streak-title">
                        {format!("{streak} day streak · ⚡ {streak_saves}/5 saves")}
                    </p>
                    <p class="complete-streak-sub">
                        "Pip approves. A Streak Save auto-protects you if you miss 24h."
                    </p>
                </div>
            </div>

            <p class="complete-review-note">
                {match new_cards {
                    0 => "No new cards added. Your Study reviews are unchanged.".to_owned(),
                    1 => "1 new card ready to review in Study.".to_owned(),
                    n => format!("{n} new cards ready to review in Study."),
                }}
            </p>

            <div class="complete-spacer"></div>

            <a href="/" class="btn btn-amber complete-continue" data-testid="complete-continue">
                "CONTINUE"
            </a>
        </div>
    }
}
