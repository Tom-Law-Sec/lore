//! TopBar (plan §4.2, lore-01): course pill / animated switcher (left),
//! then flame (streak), gem (gems), bolt (energy).
//!
//! When `interactive_switcher` is `false` (component gallery `/gallery`), renders
//! the exact Phase 1 static `日 JP` pill so visual baselines stay 100% identical.
//! When `true` (main app routes), tapping the course pill smoothly opens a
//! dropdown listing all enrolled courses plus `+ Create new course`.

use leptos::prelude::*;
use leptos_icons::Icon;
use leptos_router::hooks::use_navigate;
use lore_core::course_badge;

use crate::state::{use_course_catalog, use_game_state};

#[component]
pub fn TopBar(
    #[prop(into, default = Signal::stored(12))] streak: Signal<i32>,
    #[prop(into, default = Signal::stored(340))] gems: Signal<i32>,
    #[prop(into, default = Signal::stored(5))] energy: Signal<i32>,
    #[prop(default = false)] interactive_switcher: bool,
) -> impl IntoView {
    let course_control = if interactive_switcher {
        let catalog = use_course_catalog();
        let game_state = use_game_state();
        let navigate = use_navigate();
        let open = RwSignal::new(false);

        view! {
            <div class="course-switcher-wrap">
                <button
                    type="button"
                    class="course-pill course-pill-btn"
                    data-testid="course-switcher-btn"
                    aria-haspopup="menu"
                    aria-expanded=move || open.get().to_string()
                    on:click=move |_| open.update(|v| *v = !*v)
                >
                    {move || {
                        let cat = catalog.get();
                        let Some(active) = cat.active_course_opt() else {
                            return view! {
                                <span class="course-kanji" style="color: #FFB020;" aria-hidden="true">"LR"</span>
                                <span class="course-code">"Lore"</span>
                            }.into_any();
                        };
                        let (glyph, code, colour) = course_badge(&active.id, &active.title);
                        view! {
                            <span class="course-kanji" style=format!("color: {colour};") aria-hidden="true">{glyph}</span>
                            <span class="course-code">{code}</span>
                        }.into_any()
                    }}
                    <span class=move || {
                        if open.get() {
                            "course-chevron course-chevron-open"
                        } else {
                            "course-chevron"
                        }
                    } aria-hidden="true">
                        <Icon icon=icondata::LuChevronDown />
                    </span>
                </button>

                {move || open.get().then(|| view! {
                    <div
                        class="course-menu-backdrop"
                        on:click=move |_| open.set(false)
                    ></div>
                })}

                <div
                    class=move || {
                        if open.get() {
                            "course-menu course-menu-open"
                        } else {
                            "course-menu"
                        }
                    }
                    role="menu"
                    data-testid="course-switcher-menu"
                    aria-hidden=move || (!open.get()).to_string()
                >
                    <p class="course-menu-eyebrow">"YOUR COURSES"</p>
                    <div class="course-menu-list">
                        {move || {
                            let cat = catalog.get();
                            let active_id = cat.active_course_id.clone();
                            let completed = game_state.get().completed_lessons;
                            let nav = navigate.clone();
                            cat.courses
                                .into_iter()
                                .map(|c| {
                                    let cid = c.id.clone();
                                    let cid_click = cid.clone();
                                    let is_active = cid == active_id;
                                    let (glyph, _code, colour) = course_badge(&c.id, &c.title);
                                    let total_lessons: usize =
                                        c.units.iter().map(|u| u.lessons.len()).sum();
                                    let done_count = c
                                        .units
                                        .iter()
                                        .flat_map(|u| u.lessons.iter())
                                        .filter(|l| completed.contains(&l.id))
                                        .count();
                                    let nav_row = nav.clone();
                                    view! {
                                        <button
                                            type="button"
                                            role="menuitem"
                                            data-testid=format!("course-option-{cid}")
                                            class=if is_active {
                                                "course-menu-item course-menu-item-active"
                                            } else {
                                                "course-menu-item"
                                            }
                                            on:click=move |_| {
                                                catalog.update(|st| {
                                                    st.active_course_id = cid_click.clone();
                                                });
                                                open.set(false);
                                                nav_row("/", Default::default());
                                            }
                                        >
                                            <span
                                                class="course-menu-badge"
                                                style=format!("background: {colour};")
                                                aria-hidden="true"
                                            >
                                                {glyph}
                                            </span>
                                            <span class="course-menu-copy">
                                                <span class="course-menu-title">{c.title}</span>
                                                <span class="course-menu-meta">
                                                    {format!("{done_count} / {total_lessons} lessons")}
                                                </span>
                                            </span>
                                            {is_active.then(|| view! {
                                                <span class="course-menu-check" aria-hidden="true">
                                                    <Icon icon=icondata::LuCheck />
                                                </span>
                                            })}
                                        </button>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>
                    <div class="course-menu-divider"></div>
                    <a
                        href="/new-course"
                        role="menuitem"
                        class="course-menu-new"
                        data-testid="course-switcher-new"
                        on:click=move |_| open.set(false)
                    >
                        <span class="course-menu-plus" aria-hidden="true">
                            <Icon icon=icondata::LuPlus />
                        </span>
                        <span>"Create new course"</span>
                    </a>
                    <button type="button" class="course-menu-new" role="menuitem"
                        data-testid="manage-courses" data-endpoint=crate::state::resolve_api_url("/api/courses")
                        on:click=move |_| open.set(false)>
                        <Icon icon=icondata::LuSettings />
                        <span>"Manage courses"</span>
                    </button>
                </div>
            </div>
        }
        .into_any()
    } else {
        view! {
            <a href="/new-course" class="course-pill" aria-label="Course selector" title="Switch or request a new course">
                <span class="course-kanji" aria-hidden="true">"日"</span>
                <span class="course-code">"JP"</span>
            </a>
        }
        .into_any()
    };

    let stats_section = if interactive_switcher {
        let game_state = use_game_state();
        let streak_open = RwSignal::new(false);
        view! {
            <div class="topbar-stats topbar-stats-real">
                <button
                    type="button"
                    class="topbar-stat-btn stat-flame"
                    data-testid="topbar-streak-btn"
                    title="Streak & Streak Saves"
                    on:click=move |_| streak_open.update(|v| *v = !*v)
                >
                    <Icon icon=icondata::LuFlame/>
                    <span class="topbar-stat-count" data-testid="topbar-streak">{move || game_state.get().streak}</span>
                </button>
                <button
                    type="button"
                    class="topbar-stat-btn stat-bolt"
                    data-testid="topbar-saves-btn"
                    title="Streak Saves (auto-saves your streak after 24h missed)"
                    on:click=move |_| streak_open.update(|v| *v = !*v)
                >
                    <Icon icon=icondata::LuZap/>
                    <span class="topbar-stat-count" data-testid="topbar-streak-saves">{move || game_state.get().streak_freezes}</span>
                </button>

                {move || streak_open.get().then(|| {
                    let gs = game_state.get();
                    let today = lore_core::london_date(crate::state::now_unix_secs()).to_iso();
                    let done_today = gs.last_practice_day.as_deref() == Some(today.as_str());
                    let used_save = gs.last_save_used_day.as_deref() == Some(today.as_str());
                    view! {
                        <div class="course-menu-backdrop" on:click=move |_| streak_open.set(false)></div>
                        <div class="streak-popover" role="dialog" aria-label="Streak and Streak Saves" data-testid="streak-popover">
                            <div class="streak-pop-row">
                                <span class="stat-flame streak-pop-icon"><Icon icon=icondata::LuFlame /></span>
                                <div>
                                    <p class="streak-pop-title">{format!("{} day streak", gs.streak)}</p>
                                    <p class="streak-pop-sub">
                                        {if done_today { "Today's lesson done — streak locked in!" } else { "Complete a lesson today to keep it alive." }}
                                    </p>
                                </div>
                            </div>
                            <div class="streak-pop-divider"></div>
                            <div class="streak-pop-row">
                                <span class="stat-bolt streak-pop-icon"><Icon icon=icondata::LuZap /></span>
                                <div>
                                    <p class="streak-pop-title">{format!("{} / 5 Streak Saves", gs.streak_freezes)}</p>
                                    <p class="streak-pop-sub">
                                        "Automatically saves your streak if you miss 24 hours without a lesson. Earn more from unit chests and every 3-day streak milestone."
                                    </p>
                                </div>
                            </div>
                            {used_save.then(|| view! {
                                <p class="streak-pop-saved">"⚡ A Streak Save protected your streak today!"</p>
                            })}
                        </div>
                    }
                })}
            </div>
        }.into_any()
    } else {
        view! {
            <div class="topbar-stats">
                <span class="topbar-stat stat-flame" title="Streak">
                    <Icon icon=icondata::LuFlame/>
                    <span class="topbar-stat-count" data-testid="topbar-streak">{move || streak.get()}</span>
                </span>
                <span class="topbar-stat stat-gem" title="Gems">
                    <Icon icon=icondata::LuGem/>
                    <span class="topbar-stat-count" data-testid="topbar-gems">{move || gems.get()}</span>
                </span>
                <span class="topbar-stat stat-bolt" title="Energy">
                    <Icon icon=icondata::LuZap/>
                    <span class="topbar-stat-count" data-testid="topbar-energy">{move || energy.get()}</span>
                </span>
            </div>
        }.into_any()
    };

    view! {
        <header class="topbar">
            {course_control}
            {stats_section}
        </header>
    }
}
