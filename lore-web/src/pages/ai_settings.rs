//! AI Providers Settings screen (`/settings/ai`).
//!
//! Connects Lore to `lore-api` (configurable Server URL for Android APK / desktop)
//! and any of the 5 AI backends:
//! - Local / OpenAI-compatible engine (llama.cpp, llama-swap, Ollama, LM Studio,
//!   vLLM, TabbyAPI, KoboldCpp, text-generation-webui — default `http://127.0.0.1:8780/v1`)
//! - Claude (Anthropic API)
//! - ChatGPT (OpenAI API)
//! - Gemini (Google AI API or compatible proxy)
//! - Antigravity (OpenAI-compatible gateway)
//!
//! Raw API keys are NEVER saved in browser storage — only sent to `lore-api`
//! (`PUT /api/ai/providers`), which stores them `chmod 600` in `~/.config/lore/providers.json`.

use leptos::prelude::*;
use lore_core::{AiProviderKind, mask_secret};
use wasm_bindgen::closure::Closure;

use crate::components::Icon;
use crate::state::{
    extract_api_error, lore_fetch_json, resolve_api_url, use_ai_settings, use_server_url,
};

#[component]
pub fn AiSettingsPage() -> impl IntoView {
    let settings = use_ai_settings();
    let server_url = use_server_url();
    let selected = RwSignal::new(settings.get_untracked().active);
    let initial_cfg = settings.get_untracked().active_config();

    let base_url = RwSignal::new(initial_cfg.base_url);
    let endpoint_path = RwSignal::new(initial_cfg.endpoint_path);
    let model = RwSignal::new(initial_cfg.model);
    let api_key = RwSignal::new(String::new());
    // Provider discovery may finish after the form mounts. Never overwrite edits.
    let edited = RwSignal::new(false);
    Effect::new(move |_| {
        let remote = settings.get();
        if !edited.get_untracked() {
            let cfg = remote.active_config();
            selected.set(remote.active);
            base_url.set(cfg.base_url);
            endpoint_path.set(cfg.endpoint_path);
            model.set(cfg.model);
        }
    });

    let status = RwSignal::new(String::new());
    let status_ok = RwSignal::new(true);
    let detected_models = RwSignal::new(Vec::<String>::new());

    let select_provider = move |kind: AiProviderKind| {
        edited.set(true);
        selected.set(kind);
        let s = settings.get_untracked();
        let cfg = s
            .get(kind)
            .cloned()
            .unwrap_or_else(|| lore_core::AiProviderPublicConfig::default_for(kind));
        base_url.set(cfg.base_url);
        endpoint_path.set(cfg.endpoint_path);
        model.set(cfg.model);
        api_key.set(String::new());
        status.set(String::new());
    };

    let test_saved = move || {
        status_ok.set(true);
        status.set("Testing live connection to AI provider...".into());
        let api_endpoint = resolve_api_url("/api/ai/test");
        let cb = Closure::once(move |ok: bool, code: u16, body: String| {
            if ok && let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                let good = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                let detail = v
                    .get("detail")
                    .and_then(|x| x.as_str())
                    .unwrap_or("done")
                    .to_string();
                status_ok.set(good);
                status.set(if good {
                    format!("✓ Connected: {detail}")
                } else {
                    format!("✕ Not connected: {detail}")
                });
            } else {
                status_ok.set(false);
                status.set(format!(
                    "✕ Connection test failed: {}",
                    extract_api_error(code, &body)
                ));
            }
        });
        lore_fetch_json(&api_endpoint, "POST", "{}", 225_000, &cb);
        cb.forget();
    };

    let detect_saved = move || {
        let kind = selected.get_untracked();
        status_ok.set(true);
        status.set(format!("Detecting models served by {}...", kind.label()));
        let api_endpoint = resolve_api_url(&format!("/api/ai/models?provider={}", kind.id()));
        let cb = Closure::once(move |ok: bool, code: u16, body: String| {
            if ok && let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                let good = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                let models: Vec<String> = v
                    .get("models")
                    .and_then(|m| m.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let detail = v
                    .get("detail")
                    .and_then(|x| x.as_str())
                    .unwrap_or("no detail")
                    .to_string();
                if good && !models.is_empty() {
                    detected_models.set(models.clone());
                    model.set(models[0].clone());
                    status_ok.set(true);
                    status.set(format!(
                        "✓ {} model(s) found: {} — first one selected (you can still type your own).",
                        models.len(),
                        models.join(", ")
                    ));
                } else {
                    status_ok.set(false);
                    status.set(format!("✕ No models found: {detail}"));
                }
            } else {
                status_ok.set(false);
                status.set(format!(
                    "✕ Model detection failed: {}",
                    extract_api_error(code, &body)
                ));
            }
        });
        lore_fetch_json(&api_endpoint, "GET", "", 15_000, &cb);
        cb.forget();
    };

    let save = move |test_after: bool, detect: bool| {
        let kind = selected.get_untracked();
        let url_val = base_url.get_untracked().trim().to_string();
        let endpoint_val = endpoint_path.get_untracked().trim().to_string();
        let model_val = model.get_untracked().trim().to_string();
        let key_val = api_key.get_untracked();
        let trimmed_key = key_val.trim().to_string();

        settings.update(|s| {
            s.active = kind;
            let entry = s.get_mut(kind);
            if !url_val.is_empty() {
                entry.base_url = url_val.clone();
            }
            entry.endpoint_path = if endpoint_val.is_empty() {
                kind.default_endpoint_path().to_string()
            } else {
                endpoint_val.clone()
            };
            if kind == AiProviderKind::LocalLlama || !model_val.is_empty() {
                entry.model = model_val.clone();
            }
            if !trimmed_key.is_empty() {
                entry.key_configured = true;
                entry.key_hint = mask_secret(&trimmed_key);
            }
        });

        let payload = serde_json::json!({
            "active": kind,
            "provider": kind,
            "base_url": url_val,
            "endpoint_path": endpoint_val,
            "model": model_val,
            "api_key": if trimmed_key.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(trimmed_key) }
        })
        .to_string();

        api_key.set(String::new());
        status_ok.set(true);
        status.set(format!("Saving {} to lore-api...", kind.label()));

        let api_endpoint = resolve_api_url("/api/ai/providers");
        let cb = Closure::once(move |ok: bool, code: u16, body: String| {
            if ok {
                status_ok.set(true);
                status.set("Provider saved on this Lore server.".into());
                if test_after {
                    test_saved();
                } else if detect {
                    detect_saved();
                }
            } else {
                status_ok.set(false);
                status.set(format!(
                    "Could not save to server: {}",
                    extract_api_error(code, &body)
                ));
            }
        });
        lore_fetch_json(&api_endpoint, "PUT", &payload, 10_000, &cb);
        cb.forget();
    };

    view! {
        <div class="screen" data-testid="ai-settings-page">
            <div class="sub-header">
                <a href="/me" class="sub-back" aria-label="Back to Me">
                    <Icon icon=icondata::LuChevronLeft />
                </a>
                <div class="sub-header-copy">
                    <h1 class="screen-title">"AI Providers"</h1>
                    <p class="screen-sub">"Connect your real local model or cloud API"</p>
                </div>
            </div>

            <div class="me-goal-card">
                <label class="onboard-label" for="lore-server-url">"LORE SERVER"</label>
                <input
                    id="lore-server-url"
                    type="text"
                    class="ta-input"
                    data-testid="lore-server-url-input"
                    placeholder="this server"
                    prop:value=move || server_url.get()
                    readonly=true
                />
                <p class="onboard-note">
                    "Clear app data before switching servers to avoid mixing progress. Local offline copies remain after disconnecting."
                </p>
            </div>

            <button type="button" class="btn-primary" data-lock-server="true">"Disconnect session"</button>
            <div data-testid="teaching-team" data-team-url=resolve_api_url("/api/ai/team")></div>
            <h2 class="screen-title">"Individual providers"</h2>
            <div class="provider-list">
                {AiProviderKind::all()
                    .into_iter()
                    .map(|kind| {
                        let is_selected = move || selected.get() == kind;
                        let is_active = move || settings.get().active == kind;
                        let key_hint = move || {
                            settings
                                .get()
                                .get(kind)
                                .and_then(|p| p.key_hint.clone())
                        };
                        view! {
                            <button
                                type="button"
                                data-testid=format!("provider-card-{}", kind.id())
                                class=move || {
                                    if is_selected() {
                                        "provider-card provider-card-selected"
                                    } else {
                                        "provider-card"
                                    }
                                }
                                on:click=move |_| select_provider(kind)
                            >
                                <div class="provider-card-head">
                                    <span class="provider-card-title">{kind.label()}</span>
                                    <div class="provider-card-badges">
                                        {move || is_active().then(|| view! {
                                            <span class="pill-badge pill-green" data-testid=format!("provider-active-{}", kind.id())>
                                                "Active"
                                            </span>
                                        })}
                                        {move || key_hint().map(|h| view! {
                                            <span class="pill-badge pill-neutral">{h}</span>
                                        })}
                                    </div>
                                </div>
                                <p class="provider-card-sub">{kind.tagline()}</p>
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            <div class="me-goal-card">
                <div class="me-goal-head">
                    <span class="me-goal-title">
                        {move || format!("Configure {}", selected.get().label())}
                    </span>
                </div>

                <label class="onboard-label" for="ai-model-input">"MODEL (BLANK = AUTO-DETECT FOR LOCAL ENGINES)"</label>
                <input
                    id="ai-model-input"
                    type="text"
                    class="ta-input"
                    data-testid="ai-model-input"
                    list="ai-model-options"
                    placeholder="e.g. qwen2.5-coder-32b — or leave blank to auto-pick"
                    prop:value=move || model.get()
                    on:input=move |ev| { edited.set(true); model.set(event_target_value(&ev)); }
                />
                <datalist id="ai-model-options">
                    {move || {
                        detected_models
                            .get()
                            .into_iter()
                            .map(|m| view! { <option value=m /> })
                            .collect_view()
                    }}
                </datalist>

                <label class="onboard-label" for="ai-url-input">"LOCAL SERVER URL / BASE URL"</label>
                <input
                    id="ai-url-input"
                    type="text"
                    class="ta-input"
                    data-testid="ai-url-input"
                    placeholder="e.g. http://127.0.0.1:11434 or http://127.0.0.1:8080"
                    prop:value=move || base_url.get()
                    on:input=move |ev| { edited.set(true); base_url.set(event_target_value(&ev)); }
                />

                <label class="onboard-label" for="ai-endpoint-input">"ENDPOINT PATH / URL"</label>
                <input
                    id="ai-endpoint-input"
                    type="text"
                    class="ta-input"
                    data-testid="ai-endpoint-input"
                    placeholder="e.g. /v1/chat/completions or full endpoint URL"
                    prop:value=move || endpoint_path.get()
                    on:input=move |ev| { edited.set(true); endpoint_path.set(event_target_value(&ev)); }
                />

                <label class="onboard-label" for="ai-key-input">"API KEY (OPTIONAL FOR LOCAL)"</label>
                <input
                    id="ai-key-input"
                    type="password"
                    class="ta-input"
                    data-testid="ai-key-input"
                    placeholder="API key only. Never paste subscription cookies or login tokens."
                    prop:value=move || api_key.get()
                    on:input=move |ev| { edited.set(true); api_key.set(event_target_value(&ev)); }
                />

                <div class="kit-safety">
                    <span class="kit-safety-icon"><Icon icon=icondata::LuShield /></span>
                    <p>"Keys are forwarded only to lore-api and saved chmod 600 in ~/.config/lore/providers.json on lore-host."</p>
                </div>

                <div class="provider-actions">
                    <button
                        type="button"
                        class="btn btn-amber"
                        data-testid="ai-save-btn"
                        on:click=move |_| save(false,false)
                    >
                        "SAVE PROVIDER"
                    </button>
                    <button
                        type="button"
                        class="btn btn-ghost"
                        data-testid="ai-detect-models-btn"
                        on:click=move |_|save(false,true)
                    >
                        "SAVE & DETECT MODELS"
                    </button>
                    <button
                        type="button"
                        class="btn btn-ghost"
                        data-testid="ai-test-btn"
                        on:click=move |_| save(true,false)
                    >
                        "SAVE & TEST"
                    </button>
                </div>

                <p
                    id="ai-provider-status"
                    class=move || if status_ok.get() { "onboard-note" } else { "practical-feedback practical-feedback-warn" }
                    role="status"
                    data-testid="ai-provider-status"
                >
                    {move || status.get()}
                </p>
            </div>
        </div>
    }
}
