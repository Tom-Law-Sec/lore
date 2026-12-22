//! Winding Path screen (Phase 3 + v15 background-unit polling).
//!
//! Renders `UnitStatus::Ready` units as snaking 72px 3D lesson nodes,
//! `UnitStatus::Building`/`Queued` units with their AI syllabus summary and
//! planned lessons (automatically polling `lore-api` until they turn `Ready`),
//! and `UnitStatus::Error` units with a 1-tap Retry button.

use leptos::prelude::*;
use lore_core::{Course, UnitStatus};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;

use crate::components::{Icon, Pip, PipState, PipTrigger};
use crate::state::{lore_fetch_json, resolve_api_url, use_course_catalog, use_game_state};

#[wasm_bindgen(inline_js = "
export function lore_show_preview() {
    requestAnimationFrame(() => {
        const link=document.querySelector('[data-testid=lesson-start]');
        if(!link)return;
        link.focus({preventScroll:true});
        link.closest('.unit-banner').scrollIntoView({block:'nearest',behavior:matchMedia('(prefers-reduced-motion: reduce)').matches?'instant':'smooth'});
    });
}
export function lore_path_timeout(ms, cb) {
    setTimeout(cb, ms);
}
")]
extern "C" {
    fn lore_show_preview();
    fn lore_path_timeout(ms: u32, cb: &Closure<dyn FnMut()>);
}

fn shadow_for(hex: &str) -> &'static str {
    match hex {
        "#FFB020" => "#D98A00",
        "#14B8A6" => "#0E8C7E",
        "#7C5CFF" => "#5B3ED6",
        "#FF7A45" => "#D95B2B",
        "#3B82F6" => "#2563EB",
        _ => "#6B7085",
    }
}

fn halo_for(hex: &str) -> &'static str {
    match hex {
        "#FFB020" => "rgba(255, 176, 32, 0.16)",
        "#14B8A6" => "rgba(20, 184, 166, 0.16)",
        _ => "rgba(124, 92, 255, 0.14)",
    }
}

fn snake_offset(idx: usize) -> i32 {
    const PATTERN: [i32; 6] = [0, -44, -64, -20, 32, 56];
    PATTERN[idx % PATTERN.len()]
}

#[component]
fn ChestSvg(
    #[prop(into)] fill: Signal<&'static str>,
    #[prop(into)] clasp: Signal<&'static str>,
) -> impl IntoView {
    view! {
        <svg width="44" height="38" viewBox="0 0 44 38" aria-hidden="true">
            <rect x="2" y="13" width="40" height="23" rx="6" fill=move || fill.get() />
            <path d="M2 16C2 8.8 7.8 3 15 3h14c7.2 0 13 5.8 13 13v2H2v-2z" fill=move || fill.get() opacity="0.88" />
            <rect x="2" y="15" width="40" height="3" fill="#FFFFFF" opacity="0.45" />
            <rect x="18" y="13" width="8" height="10" rx="3" fill=move || clasp.get() />
        </svg>
    }
}

#[component]
pub fn PathEntry() -> impl IntoView {
    let selected = RwSignal::new(String::new());
    let catalog = use_course_catalog();
    let game_state = use_game_state();
    let pip_state = RwSignal::new(PipState::Idle);
    let pip_trigger = RwSignal::new(None::<PipTrigger>);
    let toast = RwSignal::new(None::<String>);
    let polling = RwSignal::new(false);

    // Poll lore-api every 8s while any unit in the active course is still building in the background.
    Effect::new(move |_| {
        let active = catalog.get().active_course();
        let needs_poll = active
            .units
            .iter()
            .any(|u| matches!(u.status, UnitStatus::Building | UnitStatus::Queued));
        if !needs_poll || polling.get() || active.id == "jp-basics" || active.id == "lore-empty" {
            return;
        }
        polling.set(true);
        let cid = active.id.clone();
        let tcb = Closure::once(move || {
            let url = resolve_api_url(&format!("/api/courses/{cid}"));
            let fcb = Closure::once(move |ok: bool, _code: u16, body: String| {
                polling.set(false);
                if ok
                    && let Ok(updated) = serde_json::from_str::<Course>(&body)
                    && !catalog.with_untracked(|c| c.courses.contains(&updated))
                {
                    catalog.update(|cat| cat.upsert_preserve_active(updated));
                }
            });
            lore_fetch_json(&url, "GET", "", 10_000, &fcb);
            fcb.forget();
        });
        lore_path_timeout(8000, &tcb);
        tcb.forget();
    });

    view! {
        <div class="path" data-testid="path-screen">
            {move || toast.get().map(|msg| view! {
                <div class="path-toast" role="status">{msg}</div>
            })}

            {move || {
                let course = catalog.get().active_course();
                let course_id_for_retry = course.id.clone();
                let ordered_ids: Vec<String> = course
                    .units
                    .iter()
                    .filter(|u| u.status == UnitStatus::Ready)
                    .flat_map(|u| u.lessons.iter().map(|l| l.id.clone()))
                    .collect();
                let ordered_stored = StoredValue::new(ordered_ids);

                course
                    .units
                    .into_iter()
                    .enumerate()
                    .map(|(u_idx, unit)| {
                    let colour = unit.colour.clone();
                    let shadow = shadow_for(&colour);
                    let halo = halo_for(&colour);
                    let eyebrow = format!("SECTION 1 · UNIT {}", u_idx + 1);
                    let title = unit.title.clone();
                    let title_ja = match lore_core::japanese_romaji(&unit.title_ja) {
                        Some(reading) => format!("{} · {reading}", unit.title_ja),
                        None => unit.title_ja.clone(),
                    };
                    let unit_id = unit.id.clone();
                    let unit_status = unit.status;
                    let unit_summary = unit.summary.clone();
                    let unit_lesson_ids: Vec<String> =
                        unit.lessons.iter().map(|l| l.id.clone()).collect();
                    let chest_id = format!("chest-{}-{unit_id}", course_id_for_retry);
                    let last_lesson_id = unit
                        .lessons
                        .last()
                        .map(|l| l.id.clone())
                        .unwrap_or_default();

                    let banner_fg = if colour == "#FFB020" {
                        "#2B2D42"
                    } else {
                        "#FFFFFF"
                    };
                    let banner_style = format!(
                        "background: {colour}; color: {banner_fg}; border-color: {colour}; border-bottom-color: {shadow};"
                    );
                    let guide_style = if colour == "#FFB020" {
                        "color: #2B2D42; border-color: rgba(43, 45, 66, 0.25); background: rgba(255, 255, 255, 0.18);"
                    } else {
                        "color: #FFFFFF; border-color: rgba(255, 255, 255, 0.35); background: rgba(255, 255, 255, 0.14);"
                    };

                    if unit_status != UnitStatus::Ready {
                        let planned: Vec<String> =
                            unit.lessons.iter().map(|l| l.title.clone()).collect();
                        let cid_retry = course_id_for_retry.clone();
                        let uid_retry = unit_id.clone();
                        let is_err = unit_status == UnitStatus::Error;
                        return view! {
                            <section class="path-unit">
                                <div class="unit-banner unit-banner-muted" style=banner_style>
                                    <div class="unit-banner-copy">
                                        <span class="unit-banner-eyebrow">{eyebrow}</span>
                                        <h2 class="unit-banner-title">{title}</h2>
                                        <span class="unit-banner-ja">{title_ja}</span>
                                    </div>
                                    <span class=if is_err { "pill-badge pill-coral" } else { "pill-badge pill-amber" }>
                                        {if is_err { "Error" } else { "Building..." }}
                                    </span>
                                </div>
                                <div class="me-goal-card path-bg-unit-card" data-testid=format!("unit-building-{unit_id}")>
                                    <p class="onboard-note">
                                        {if !unit_summary.is_empty() {
                                            unit_summary
                                        } else if is_err {
                                            "Background build hit an error. Retry when your AI provider is reachable.".into()
                                        } else {
                                            "Building full lessons, quizzes, and video explainers in the background...".into()
                                        }}
                                    </p>
                                    {(!planned.is_empty()).then(|| view! {
                                        <ul class="teach-points-list">
                                            {planned.into_iter().map(|lt| view! { <li>{lt}</li> }).collect_view()}
                                        </ul>
                                    })}
                                    {is_err.then(|| view! {
                                        <button
                                            type="button"
                                            class="btn btn-amber"
                                            on:click=move |_| {
                                                let url = resolve_api_url(&format!(
                                                    "/api/courses/{cid_retry}/units/{uid_retry}/retry"
                                                ));
                                                let cid_retry=cid_retry.clone();let uid_retry=uid_retry.clone();
                                                let cb = Closure::once(move |ok: bool, _code: u16, _body: String| {
                                                    if ok {
                                                        toast.set(Some("Retry queued after the current build.".into()));
                                                        catalog.update(|cat| {
                                                            if let Some(c)=cat.courses.iter_mut().find(|c|c.id==cid_retry)
                                                                && let Some(unit)=c.units.iter_mut().find(|u|u.id==uid_retry){unit.status=UnitStatus::Queued;}
                                                        });
                                                    } else {
                                                        toast.set(Some("Could not start retry — check lore-api.".into()));
                                                    }
                                                });
                                                lore_fetch_json(&url, "POST", "{}", 10_000, &cb);
                                                cb.forget();
                                            }
                                        >
                                            "Retry unit build"
                                        </button>
                                    })}
                                </div>
                            </section>
                        }.into_any();
                    }

                    let chest_ready = {
                        let lids = unit_lesson_ids.clone();
                        Memo::new(move |_| {
                            let gs = game_state.get();
                            !lids.is_empty() && lids.iter().all(|id| gs.completed_lessons.contains(id))
                        })
                    };
                    let chest_claimed = {
                        let cid = chest_id.clone();
                        Memo::new(move |_| game_state.get().claimed_chests.contains(&cid))
                    };

                    let previews=unit.lessons.iter().map(|l|(l.id.clone(),l.title.clone(),l.objective.clone())).collect::<Vec<_>>();
                    let base_idx = u_idx * 4;
                    let nodes = unit
                        .lessons
                        .iter()
                        .enumerate()
                        .map(|(l_idx, lesson)| {
                            let lid = lesson.id.clone();
                            let lid_check = lid.clone();
                            let lid_cur = lid.clone();
                            let choice=StoredValue::new(lid.clone());
                            let offset = snake_offset(base_idx + l_idx);
                            let c_active = colour.clone();
                            let s_active = shadow;
                            let h_active = halo;
                            let node_title = lesson.title.clone();

                            view! {
                                <div
                                    class="path-node-row"
                                    style=format!("transform: translateX({offset}px);")
                                >
                                    {move || {
                                        let gs = game_state.get();
                                        let is_done = gs.completed_lessons.contains(&lid_check);
                                        let is_current = ordered_stored.with_value(|ids| {
                                            gs.current_lesson_id(ids) == Some(lid_cur.as_str())
                                        }) && !is_done;

                                        let aria = format!("Preview lesson {}: {}", l_idx+1, node_title);

                                        let style = if is_done || is_current {
                                            format!(
                                                "background: {c_active}; border-color: {c_active}; border-bottom-color: {s_active}; color: #FFFFFF;"
                                            )
                                        } else {
                                            "background: #E3E5EB; border-color: #E3E5EB; border-bottom-color: #C7CBD6; color: #9DA3B5;".to_string()
                                        };

                                        let cls = if is_current {
                                            "node node-current path-start"
                                        } else if is_done {
                                            "node node-done"
                                        } else {
                                            "node node-locked"
                                        };

                                        let icon = if is_done {
                                            view! { <Icon icon=icondata::LuCheck /> }.into_any()
                                        } else {
                                            view! { <Icon icon=icondata::LuStar /> }.into_any()
                                        };

                                        view! {
                                            <div class="path-node-wrap">
                                                {is_current.then(|| view! {
                                                    <div
                                                        class="node-halo"
                                                        style=format!("background: {h_active};")
                                                        aria-hidden="true"
                                                    ></div>
                                                })}
                                                <button type="button"
                                                    aria-pressed=move||selected.with(|id|choice.with_value(|v|id==v)).to_string()
                                                    on:click=move |_|{selected.set(choice.get_value());lore_show_preview();}
                                                    class=cls
                                                    style=style
                                                    aria-label=aria
                                                >
                                                    <span class="node-icon">{icon}</span>
                                                </button>
                                                {is_current.then(|| view! {
                                                    <div class="path-pip-anchor" aria-hidden="true">
                                                        <Pip state=pip_state.read_only() trigger=pip_trigger />
                                                    </div>
                                                })}
                                            </div>
                                        }
                                    }}
                                </div>
                            }
                        })
                        .collect_view();

                    let chest_offset = snake_offset(base_idx + unit.lessons.len());
                    let trophy_offset = 0;
                    let chest_id_click = chest_id.clone();

                    view! {
                        <section class="path-unit">
                            <div class="unit-banner" style=banner_style>
                                <div class="unit-banner-copy">
                                    {move || {
                                        let current=selected.get();
                                        if let Some((i,(id,name,goal)))=previews.iter().enumerate().find(|(_,l)|l.0==current) {
                                            view!{
                                                <span class="unit-banner-eyebrow">{format!("Unit {} · Lesson {} of {}",u_idx+1,i+1,previews.len())}</span>
                                                <h2 class="unit-banner-title" id=format!("lesson-label-{u_idx}")>{name.clone()}</h2>
                                                <span class="unit-banner-ja">{goal.clone()}</span>
                                                <a class="preview-start" data-testid="lesson-start" aria-describedby=format!("lesson-label-{u_idx}") href=format!("/lesson/{id}")>"Start "<Icon icon=icondata::LuArrowRight /></a>
                                            }.into_any()
                                        }else{
                                            view!{
                                                <span class="unit-banner-eyebrow">{eyebrow.clone()}</span>
                                                <h2 class="unit-banner-title">{title.clone()}</h2>
                                                <span class="unit-banner-ja">{title_ja.clone()}</span>
                                            }.into_any()
                                        }
                                    }}
                                </div>
                                <a
                                    href="/study"
                                    class="unit-guide-btn"
                                    style=guide_style
                                    aria-label="Open study guide"
                                >
                                    <Icon icon=icondata::LuBookOpen />
                                </a>
                            </div>

                            <div class="unit-nodes">
                                {nodes}

                                <div
                                    class="path-node-row"
                                    style=format!("transform: translateX({chest_offset}px);")
                                >
                                    <button
                                        type="button"
                                        class="chest-node"
                                        aria-label="Unit bonus chest"
                                        on:click=move |_| {
                                            if chest_claimed.get_untracked() {
                                                toast.set(Some("Chest already claimed!".into()));
                                            } else if chest_ready.get_untracked() {
                                                let mut claimed = false;
                                                game_state.update(|gs| {
                                                    claimed = gs.claim_streak_save_chest(&chest_id_click);
                                                });
                                                if claimed {
                                                    toast.set(Some("⚡ +1 Streak Save claimed!".into()));
                                                } else {
                                                    toast.set(Some("Chest already claimed!".into()));
                                                }
                                            } else {
                                                toast.set(Some("Finish this unit's lessons to unlock the chest.".into()));
                                            }
                                        }
                                    >
                                        <ChestSvg
                                            fill=Signal::derive(move || {
                                                if chest_ready.get() && !chest_claimed.get() {
                                                    "#FFB020"
                                                } else {
                                                    "#D1D5DF"
                                                }
                                            })
                                            clasp=Signal::derive(move || {
                                                if chest_ready.get() && !chest_claimed.get() {
                                                    "#D98A00"
                                                } else {
                                                    "#8F95A8"
                                                }
                                            })
                                        />
                                    </button>
                                </div>

                                <div
                                    class="path-node-row"
                                    style=format!("transform: translateX({trophy_offset}px);")
                                >
                                    <a
                                        href=format!("/lesson/{last_lesson_id}")
                                        class=move || {
                                            if chest_ready.get() {
                                                "trophy-node node-done"
                                            } else {
                                                "trophy-node node-locked"
                                            }
                                        }
                                        style=move || {
                                            if chest_ready.get() {
                                                format!(
                                                    "background: {colour}; border-color: {colour}; border-bottom-color: {shadow}; color: #FFFFFF;"
                                                )
                                            } else {
                                                "background: #E3E5EB; border-color: #E3E5EB; border-bottom-color: #C7CBD6; color: #9DA3B5;".to_string()
                                            }
                                        }
                                        aria-label="Unit checkpoint"
                                    >
                                        <span class="node-icon">
                                            <Icon icon=icondata::LuTrophy />
                                        </span>
                                    </a>
                                </div>
                            </div>
                        </section>
                    }.into_any()
                })
                .collect_view()
            }}

            <div class="path-new-course-wrap">
                <a href="/new-course" class="btn btn-ghost path-new-course" data-testid="path-new-course">
                    "+ Request a new course"
                </a>
            </div>
        </div>
    }
}
