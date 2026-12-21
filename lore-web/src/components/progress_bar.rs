//! Progress bar (plan §4.1, lore-04): `--correct` fill on a `--line` track.
//! `value` is a 0.0–1.0 fraction, clamped. Static for the Phase 1 primitive
//! gallery; a reactive `Signal<f64>` variant can land with the lesson screen.

use leptos::prelude::*;

#[component]
pub fn ProgressBar(value: f64, #[prop(optional)] label: Option<&'static str>) -> impl IntoView {
    let pct = (value.clamp(0.0, 1.0) * 100.0).round() as i32;
    view! {
        <div
            class="progress"
            role="progressbar"
            aria-valuenow=pct
            aria-valuemin=0
            aria-valuemax=100
            aria-label=label.unwrap_or("Progress")
        >
            <div class="progress-fill" style=move || format!("width: {pct}%")></div>
        </div>
    }
}
