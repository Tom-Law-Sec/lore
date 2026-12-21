//! App card (plan §4.1, Gemini Q2): radius 16px, 2px `--line` border, 4px
//! bottom lip, surface background. (The 20px radius in pip-states.html is only
//! that showcase grid — app cards use `--radius-card` = 16px.)

use leptos::prelude::*;

#[component]
pub fn Card(
    #[prop(optional)] title: Option<&'static str>,
    #[prop(optional, into)] on_click: Option<Callback<()>>,
    children: Children,
) -> impl IntoView {
    let clickable = on_click.is_some();
    view! {
        <section
            class="card"
            class:clickable=clickable
            on:click=move |_| if let Some(cb) = on_click { cb.run(()) }
        >
            {title.map(|t| view! { <h3 class="card-title">{t}</h3> })}
            <div class="card-body">{children()}</div>
        </section>
    }
}
