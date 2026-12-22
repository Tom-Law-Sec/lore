//! Cloud Storage & Video Backend Settings (`/settings/storage`).
//!
//! Lets learners connect **Nextcloud (WebDAV)**, **Google Drive**, or **OneDrive**,
//! plus an optional **Piped** instance URL for privacy-friendly video clip embeds
//! as an alternative to NewPipe playback. Raw credentials are NEVER stored in browser
//! storage — they are forwarded only to `lore-api` (`chmod 600` on `lore-host`).

use leptos::prelude::*;
use lore_core::{CloudStorageKind, mask_secret};
use wasm_bindgen::prelude::*;

use crate::components::Icon;
use crate::state::{lore_fetch_json, resolve_api_url, use_storage_settings};
use wasm_bindgen::closure::Closure;

#[wasm_bindgen(inline_js = "
export function lore_set_text_by_id(id, text) {
    const el = document.getElementById(id);
    if (el) el.textContent = text;
}
")]
extern "C" {
    fn lore_set_text_by_id(id: &str, text: &str);
}

fn lore_storage_save_remote(payload_json: &str, status_id: &str) {
    let url = resolve_api_url("/api/storage/providers");
    let sid = status_id.to_string();
    let cb = Closure::once(move |ok: bool, status: u16, _body: String| {
        if ok {
            lore_set_text_by_id(
                &sid,
                "Saved to lore-api (credentials stored chmod 600 on lore-host).",
            );
        } else if status == 0 {
            lore_set_text_by_id(
                &sid,
                "Saved locally. Connect lore-api to persist credentials chmod 600.",
            );
        } else {
            lore_set_text_by_id(
                &sid,
                &format!("Saved locally (lore-api returned HTTP {status})."),
            );
        }
    });
    lore_fetch_json(&url, "PUT", payload_json, 10_000, &cb);
    cb.forget();
}

fn lore_storage_test_remote(provider_id: &str, status_id: &str) {
    lore_set_text_by_id(status_id, "Testing storage endpoint...");
    let url = resolve_api_url("/api/storage/test");
    let body = serde_json::json!({ "provider": provider_id }).to_string();
    let sid = status_id.to_string();
    let cb = Closure::once(move |ok: bool, _status: u16, resp: String| {
        if ok && let Ok(v) = serde_json::from_str::<serde_json::Value>(&resp) {
            let good = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
            let detail = v.get("detail").and_then(|x| x.as_str()).unwrap_or("done");
            if good {
                lore_set_text_by_id(&sid, &format!("Connected: {detail}"));
            } else {
                lore_set_text_by_id(&sid, &format!("Not connected: {detail}"));
            }
        } else {
            lore_set_text_by_id(&sid, "Could not reach lore-api server.");
        }
    });
    lore_fetch_json(&url, "POST", &body, 15_000, &cb);
    cb.forget();
}

#[component]
pub fn StorageSettingsPage() -> impl IntoView {
    let settings = use_storage_settings();
    let selected = RwSignal::new(CloudStorageKind::Nextcloud);
    let initial = settings
        .get_untracked()
        .get(CloudStorageKind::Nextcloud)
        .cloned()
        .unwrap_or_else(|| {
            lore_core::CloudStoragePublicConfig::default_for(CloudStorageKind::Nextcloud)
        });

    let endpoint_url = RwSignal::new(initial.endpoint_url);
    let folder_path = RwSignal::new(initial.folder_path);
    let enabled = RwSignal::new(initial.enabled);
    let credential = RwSignal::new(String::new());
    let piped_url = RwSignal::new(settings.get_untracked().piped_instance_url);
    let status = RwSignal::new(String::new());

    let select_kind = move |kind: CloudStorageKind| {
        selected.set(kind);
        let cfg = settings
            .get_untracked()
            .get(kind)
            .cloned()
            .unwrap_or_else(|| lore_core::CloudStoragePublicConfig::default_for(kind));
        endpoint_url.set(cfg.endpoint_url);
        folder_path.set(cfg.folder_path);
        enabled.set(cfg.enabled);
        credential.set(String::new());
        status.set(String::new());
    };

    let on_save = move |_| {
        let kind = selected.get_untracked();
        let url_val = endpoint_url.get_untracked().trim().to_string();
        let folder_val = folder_path.get_untracked().trim().to_string();
        let enabled_val = enabled.get_untracked();
        let cred_raw = credential.get_untracked();
        let cred_trimmed = cred_raw.trim().to_string();
        let piped_val = piped_url.get_untracked().trim().to_string();

        settings.update(|s| {
            s.piped_instance_url = piped_val.clone();
            let entry = s.get_mut(kind);
            if !url_val.is_empty() {
                entry.endpoint_url = url_val.clone();
            }
            if !folder_val.is_empty() {
                entry.folder_path = folder_val.clone();
            }
            entry.enabled = enabled_val;
            if !cred_trimmed.is_empty() {
                entry.credential_configured = true;
                entry.credential_hint = mask_secret(&cred_trimmed);
            }
        });

        let payload = serde_json::json!({
            "provider": kind,
            "endpoint_url": url_val,
            "folder_path": folder_val,
            "enabled": enabled_val,
            "credential": if cred_trimmed.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(cred_trimmed) },
            "piped_instance_url": piped_val
        });
        credential.set(String::new());
        status.set(format!("{} configuration saved.", kind.label()));
        lore_storage_save_remote(&payload.to_string(), "storage-status");
    };

    let on_test = move |_| {
        lore_storage_test_remote(selected.get_untracked().id(), "storage-status");
    };

    view! {
        <div class="screen" data-testid="storage-settings-page">
            <div class="sub-header">
                <a href="/me" class="sub-back" aria-label="Back to Me">
                    <Icon icon=icondata::LuChevronLeft />
                </a>
                <div class="sub-header-copy">
                    <h1 class="screen-title">"Cloud Storage & Video"</h1>
                    <p class="screen-sub">"Lore saves these connections but does not copy files to them yet. The Piped address is used for video."</p>
                </div>
            </div>

            <div class="provider-list">
                {CloudStorageKind::all()
                    .into_iter()
                    .map(|kind| {
                        let is_selected = move || selected.get() == kind;
                        let is_enabled = move || {
                            settings
                                .get()
                                .get(kind)
                                .is_some_and(|p| p.enabled)
                        };
                        let hint = move || {
                            settings
                                .get()
                                .get(kind)
                                .and_then(|p| p.credential_hint.clone())
                        };
                        view! {
                            <button
                                type="button"
                                data-testid=format!("storage-card-{}", kind.id())
                                class=move || {
                                    if is_selected() {
                                        "provider-card provider-card-selected"
                                    } else {
                                        "provider-card"
                                    }
                                }
                                on:click=move |_| select_kind(kind)
                            >
                                <div class="provider-card-head">
                                    <span class="provider-card-title">{kind.label()}</span>
                                    <div class="provider-card-badges">
                                        {move || is_enabled().then(|| view! {
                                            <span class="pill-badge pill-green" data-testid=format!("storage-enabled-{}", kind.id())>
                                                "Enabled"
                                            </span>
                                        })}
                                        {move || hint().map(|h| view! {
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
                    <button
                        type="button"
                        class=move || if enabled.get() { "chip chip-selected" } else { "chip" }
                        data-testid="storage-enable-toggle"
                        on:click=move |_| enabled.update(|v| *v = !*v)
                    >
                        {move || if enabled.get() { "On" } else { "Off" }}
                    </button>
                </div>

                <label class="onboard-label" for="storage-url-input">"ENDPOINT URL"</label>
                <input
                    id="storage-url-input"
                    type="text"
                    class="ta-input"
                    prop:value=move || endpoint_url.get()
                    on:input=move |ev| endpoint_url.set(event_target_value(&ev))
                />

                <label class="onboard-label" for="storage-folder-input">"SYNC FOLDER"</label>
                <input
                    id="storage-folder-input"
                    type="text"
                    class="ta-input"
                    prop:value=move || folder_path.get()
                    on:input=move |ev| folder_path.set(event_target_value(&ev))
                />

                <label class="onboard-label" for="storage-cred-input">"APP PASSWORD / OAUTH TOKEN"</label>
                <input
                    id="storage-cred-input"
                    type="password"
                    class="ta-input"
                    placeholder="Never stored in browser localStorage"
                    prop:value=move || credential.get()
                    on:input=move |ev| credential.set(event_target_value(&ev))
                />

                <label class="onboard-label" for="piped-url-input">"OPTIONAL PIPED INSTANCE (VIDEO CLIPS)"</label>
                <input
                    id="piped-url-input"
                    type="text"
                    class="ta-input"
                    placeholder="Leave blank to use NewPipe"
                    prop:value=move || piped_url.get()
                    on:input=move |ev| piped_url.set(event_target_value(&ev))
                />

                <div class="kit-safety">
                    <span class="kit-safety-icon"><Icon icon=icondata::LuShield /></span>
                    <p>"Credentials are forwarded only to lore-api and saved chmod 600 in ~/.config/lore/cloud_storage.json on lore-host."</p>
                </div>

                <div class="provider-actions">
                    <button
                        type="button"
                        class="btn btn-amber"
                        data-testid="storage-save-btn"
                        on:click=on_save
                    >
                        "SAVE STORAGE"
                    </button>
                    <button
                        type="button"
                        class="btn btn-ghost"
                        on:click=on_test
                    >
                        "TEST"
                    </button>
                </div>

                <p id="storage-status" class="onboard-note" role="status" data-testid="storage-status">
                    {move || status.get()}
                </p>
            </div>
        </div>
    }
}
