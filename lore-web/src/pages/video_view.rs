//! Course video library. Use NewPipe by default, with separate external links.
use leptos::prelude::*;
use lore_core::{VideoSnippet, is_japanese_course, seed_video_snippets};

use crate::components::Icon;
use crate::state::{Watched, use_course_catalog, use_storage_settings};

#[component]
pub fn VideoClipsView() -> impl IntoView {
    let catalog = use_course_catalog();
    let storage = use_storage_settings();
    let watched = expect_context::<Watched>().0;
    let playing_id = RwSignal::new(None::<String>);

    // Keep an open player mounted when unrelated units arrive from the server.
    let video_course = Memo::new(move |_| catalog.get().active_course().id);
    view! {
        <div class="screen" data-testid="video-clips-page">
            <div class="sub-header">
                <a href="/study" class="sub-back" aria-label="Back to Study">
                    <Icon icon=icondata::LuChevronLeft />
                </a>
                <div class="sub-header-copy">
                    <h1 class="screen-title">"Video clips"</h1>
                    <p class="screen-sub">"Real explainer videos for your active course — NewPipe player"</p>
                </div>
            </div>

            <div class="video-list">
                {move || {
                    let _=video_course.get();
                    let active = catalog.get_untracked().active_course();
                    let piped = storage.get().piped_instance_url;
                    let piped_opt = (!piped.trim().is_empty()).then_some(piped);

                    let mut seen = std::collections::HashSet::new();
                    let mut clips: Vec<VideoSnippet> = active
                        .units
                        .iter()
                        .flat_map(|u| u.lessons.iter())
                        .flat_map(|l| l.teach_cards.iter())
                        .filter_map(|tc| tc.video.clone())
                        .filter(|v| seen.insert(v.video_id.clone()))
                        .collect();

                    if clips.is_empty() && is_japanese_course(&active.id, &active.title) {
                        clips = seed_video_snippets(&active.id, &active.title);
                    }

                    if clips.is_empty() {
                        return view! {
                            <div class="me-goal-card">
                                <p class="lab-title">"No video explainers saved for this course yet"</p>
                                <p class="onboard-note">
                                    "Generate a course with lore-api connected to SearXNG to automatically attach real explainers to every unit."
                                </p>
                            </div>
                        }.into_any();
                    }

                    clips
                        .into_iter()
                        .map(|clip| {
                            let id_play = clip.id.clone();
                            let id_play_lbl = clip.id.clone();
                            let id_check_play = clip.id.clone();
                            let id_watch = clip.id.clone();
                            let id_watch_btn = clip.id.clone();
                            let id_watch_lbl = clip.id.clone();
                            let id_watch_cls = clip.id.clone();
                            let window_label = clip.clip_window_label();
                            let embed = clip.piped_url(piped_opt.as_deref());
                            let youtube = clip.youtube_url();
                            let source=crate::state::resolve_api_url(&format!("/api/newpipe/{}/clip.mpd",clip.video_id));
                            let start=clip.start_secs;
                            let end=clip.end_secs;
                            let label=if embed.is_some(){"Play Piped"}else{"Play NewPipe"};

                            view! {
                                <article class="video-card" data-testid="video-card">
                                    <div class="video-head">
                                        <span class="pill-badge pill-amber">{window_label}</span>
                                        <span class="screen-sub">{clip.full_duration_label}</span>
                                    </div>
                                    <h2 class="video-title">{clip.title}</h2>
                                    <p class="video-meta">
                                        {format!("{} · Lesson {}", clip.creator, clip.lesson_id)}
                                    </p>
                                    <p class="video-why">{clip.why_relevant}</p>

                                    {move || (playing_id.get().as_deref() == Some(id_check_play.as_str())).then(|| view! {
                                        <div class="video-embed-wrap">
                                            {if let Some(url)=embed.clone(){view!{
                                             <iframe class="video-iframe" src=url title="Piped video" allowfullscreen=true></iframe>
                                         }.into_any()}else{view!{
                                             <video class="video-iframe lore-newpipe" data-manifest=source.clone() data-start=start data-end=end
                                                 aria-label="NewPipe video" controls=true playsinline=true></video>
                                         }.into_any()}}
                                        </div>
                                    })}

                                    <div class="video-notes">
                                        <p class="onboard-label">"CLIP NOTES"</p>
                                        <ul>
                                            {clip.notes.into_iter().map(|n| view! { <li>{n}</li> }).collect_view()}
                                        </ul>
                                    </div>

                                    <div class="video-actions">
                                        <button
                                            type="button"
                                            class="btn btn-teal video-btn"
                                            on:click=move |_| {
                                                let target = id_play.clone();
                                                playing_id.update(|cur| {
                                                    if cur.as_deref() == Some(target.as_str()) {
                                                        *cur = None;
                                                    } else {
                                                        *cur = Some(target);
                                                    }
                                                });
                                            }
                                        >
                                            <Icon icon=icondata::LuPlay />
                                            <span>
                                                {move || if playing_id.get().as_deref() == Some(id_play_lbl.as_str()) { "HIDE" } else { label }}
                                            </span>
                                        </button>
                                        <a
                                            href=youtube
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            class="btn btn-ghost video-btn"
                                            data-testid=format!("video-youtube-{}", clip.id)
                                        >
                                            <Icon icon=icondata::LuExternalLink />
                                            <span>"YouTube ↗"</span>
                                        </a>
                                    </div>

                                    <button
                                        type="button"
                                        data-testid=format!("video-watch-{}", id_watch_btn)
                                        class=move || {
                                            if watched.get().contains(&id_watch_cls) {
                                                "btn btn-correct video-watch-btn"
                                            } else {
                                                "btn btn-ghost video-watch-btn"
                                            }
                                        }
                                        on:click=move |_| {
                                            let wid = id_watch.clone();
                                            watched.update(|set| {
                                                if set.contains(&wid) {
                                                    set.remove(&wid);
                                                } else {
                                                    set.insert(wid);
                                                }
                                            });
                                        }
                                    >
                                        {move || if watched.get().contains(&id_watch_lbl) {
                                            "WATCHED ✓"
                                        } else {
                                            "MARK CLIP WATCHED"
                                        }}
                                    </button>
                                </article>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>
        </div>
    }
}
