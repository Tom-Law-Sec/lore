//! Cloud storage connections (`Nextcloud`, `Google Drive`, `OneDrive`), optional
//! Piped video instance setting, and practical file-submission review endpoint.
//!
//! Secret invariant: raw app passwords / OAuth tokens live ONLY in a `chmod 600`
//! JSON file (`LORE_CLOUD_STORAGE_FILE` or `~/.config/lore/cloud_storage.json`),
//! never in SQLite or API responses.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lore_core::{
    CloudStorageKind, CloudStorageSettings, SubmissionReview, mask_secret,
    review_submission_locally,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::routes::AppState;

pub async fn ensure_table(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS cloud_storage_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            json TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );",
    )
    .execute(pool)
    .await?;
    Ok(())
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn secrets_path() -> PathBuf {
    if let Ok(raw) = std::env::var("LORE_CLOUD_STORAGE_FILE")
        && !raw.trim().is_empty()
    {
        return PathBuf::from(raw);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config/lore/cloud_storage.json")
}

fn load_secrets() -> HashMap<String, String> {
    let Ok(raw) = std::fs::read_to_string(secrets_path()) else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_secrets(map: &HashMap<String, String>) -> Result<(), String> {
    let path = secrets_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
    }
    let data = serde_json::to_string_pretty(map).map_err(|e| format!("serialize secrets: {e}"))?;
    std::fs::write(&path, data).map_err(|e| format!("write secrets file: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("chmod 600 secrets file: {e}"))?;
    }
    Ok(())
}

async fn load_settings_from_db(pool: &SqlitePool) -> Result<CloudStorageSettings, sqlx::Error> {
    let row = sqlx::query("SELECT json FROM cloud_storage_settings WHERE id = 1")
        .fetch_optional(pool)
        .await?;
    let mut settings = row
        .and_then(|r| r.try_get::<String, _>("json").ok())
        .and_then(|s| serde_json::from_str::<CloudStorageSettings>(&s).ok())
        .unwrap_or_default();
    settings.normalize();
    Ok(settings)
}

async fn save_settings_to_db(
    pool: &SqlitePool,
    settings: &CloudStorageSettings,
) -> Result<(), sqlx::Error> {
    let mut sanitized = settings.clone();
    sanitized.normalize();
    for p in &mut sanitized.providers {
        p.credential_configured = false;
        p.credential_hint = None;
    }
    let json = serde_json::to_string(&sanitized).unwrap_or_default();
    sqlx::query(
        "INSERT INTO cloud_storage_settings (id, json, updated_at) VALUES (1, ?, ?)
         ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
    )
    .bind(&json)
    .bind(now_unix_secs())
    .execute(pool)
    .await?;
    Ok(())
}

fn enrich(settings: &mut CloudStorageSettings, secrets: &HashMap<String, String>) {
    settings.normalize();
    for p in &mut settings.providers {
        if let Some(val) = secrets.get(p.kind.id()).filter(|s| !s.trim().is_empty()) {
            p.credential_configured = true;
            p.credential_hint = mask_secret(val);
        } else {
            p.credential_configured = false;
            p.credential_hint = None;
        }
    }
}

#[derive(Deserialize)]
pub struct UpdateStorageRequest {
    pub provider: Option<CloudStorageKind>,
    pub endpoint_url: Option<String>,
    pub folder_path: Option<String>,
    pub enabled: Option<bool>,
    pub credential: Option<String>,
    #[serde(default)]
    pub clear_credential: bool,
    pub piped_instance_url: Option<String>,
}

#[derive(Deserialize)]
pub struct StorageTestRequest {
    pub provider: CloudStorageKind,
}

#[derive(Serialize)]
pub struct StorageTestResponse {
    pub ok: bool,
    pub provider: String,
    pub detail: String,
}

pub async fn get_storage_providers(
    State(state): State<AppState>,
) -> Result<Json<CloudStorageSettings>, StatusCode> {
    let mut settings = load_settings_from_db(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    enrich(&mut settings, &load_secrets());
    Ok(Json(settings))
}

pub async fn put_storage_providers(
    State(state): State<AppState>,
    Json(req): Json<UpdateStorageRequest>,
) -> Result<Json<CloudStorageSettings>, StatusCode> {
    let mut settings = load_settings_from_db(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut secrets = load_secrets();

    if let Some(piped) = req.piped_instance_url {
        let trimmed = piped.trim();
        if !trimmed.is_empty()
            && !trimmed.starts_with("http://")
            && !trimmed.starts_with("https://")
        {
            return Err(StatusCode::BAD_REQUEST);
        }
        settings.piped_instance_url = trimmed.trim_end_matches('/').to_string();
    }

    if let Some(kind) = req.provider {
        let entry = settings.get_mut(kind);
        if let Some(url) = req.endpoint_url {
            let trimmed = url.trim();
            if !trimmed.is_empty() {
                if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
                    return Err(StatusCode::BAD_REQUEST);
                }
                entry.endpoint_url = trimmed.trim_end_matches('/').to_string();
            }
        }
        if let Some(folder) = req.folder_path {
            let trimmed = folder.trim();
            if !trimmed.is_empty() {
                entry.folder_path = trimmed.to_string();
            }
        }
        if let Some(enabled) = req.enabled {
            entry.enabled = enabled;
        }
        if req.clear_credential {
            secrets.remove(kind.id());
            save_secrets(&secrets).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        } else if let Some(cred) = req.credential {
            let trimmed = cred.trim();
            if !trimmed.is_empty() {
                secrets.insert(kind.id().to_string(), trimmed.to_string());
                save_secrets(&secrets).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            }
        }
    }

    save_settings_to_db(&state.pool, &settings)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    enrich(&mut settings, &secrets);
    Ok(Json(settings))
}

pub async fn post_storage_test(
    State(state): State<AppState>,
    Json(req): Json<StorageTestRequest>,
) -> Result<Json<StorageTestResponse>, StatusCode> {
    let settings = load_settings_from_db(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some(cfg) = settings.get(req.provider).cloned() else {
        return Err(StatusCode::NOT_FOUND);
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    match client.head(&cfg.endpoint_url).send().await {
        Ok(resp) => Ok(Json(StorageTestResponse {
            ok: resp.status().is_success() || resp.status().as_u16() == 401,
            provider: req.provider.label().to_string(),
            detail: format!("Endpoint responded HTTP {}", resp.status()),
        })),
        Err(e) => Ok(Json(StorageTestResponse {
            ok: false,
            provider: req.provider.label().to_string(),
            detail: format!("Unreachable: {e}"),
        })),
    }
}

#[derive(Deserialize)]
pub struct SubmissionReviewRequest {
    pub filename: String,
    pub topic: String,
    #[serde(default)]
    pub text_preview: String,
    #[serde(default)]
    pub header_hex: String,
}

fn decode_hex_bytes(hex_str: &str) -> Vec<u8> {
    let clean: String = hex_str.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (0..clean.len() / 2)
        .filter_map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// `POST /api/review/submission` — safely inspects an uploaded practical file's
/// magic bytes, extension, preview text, and (for code files) runs a real
/// server-side compiler/syntax check inside rootless `bwrap`.
pub async fn post_review_submission(
    Json(req): Json<SubmissionReviewRequest>,
) -> Json<SubmissionReview> {
    let mut header = decode_hex_bytes(&req.header_hex);
    if header.is_empty() {
        header = req.text_preview.bytes().take(16).collect();
    }
    let mut rev = review_submission_locally(&req.filename, &req.text_preview, &header, &req.topic);

    if !req.text_preview.trim().is_empty()
        && let Some(check) =
            crate::sandbox::analyze_source_code(&req.filename, &req.text_preview).await
    {
        rev.compiler_tool = Some(check.tool.clone());
        rev.compiler_passed = Some(check.passed);
        rev.compiler_output = Some(check.diagnostics.clone());
        if check.passed {
            rev.strengths
                .push(format!("Server {} check passed with 0 errors.", check.tool));
            rev.score_pct = rev.score_pct.saturating_add(10).min(100);
        } else {
            rev.passed = false;
            rev.score_pct = rev.score_pct.min(45);
            let summary = check
                .diagnostics
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("Syntax or type error detected")
                .trim();
            rev.best_practice_notes
                .insert(0, format!("Server {} error: {summary}", check.tool));
        }
    }

    Json(rev)
}

#[cfg(test)]
mod tests {
    use crate::{db, routes};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn send_http(
        addr: std::net::SocketAddr,
        method: &str,
        path: &str,
        body: Option<&str>,
    ) -> String {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req = match body {
            Some(b) => format!(
                "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",
                b.len()
            ),
            None => {
                format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            }
        };
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = String::new();
        stream.read_to_string(&mut buf).await.unwrap();
        buf
    }

    #[tokio::test]
    async fn cloud_storage_secrets_are_0600_and_review_submission_handles_rust_and_pcap() {
        let tmp_path =
            std::env::temp_dir().join(format!("lore-storage-test-{}.json", std::process::id()));
        unsafe {
            std::env::set_var("LORE_CLOUD_STORAGE_FILE", &tmp_path);
        }

        let pool = db::init_db("sqlite::memory:").await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = routes::build_router_with_token(pool, None);
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.ok();
        });

        let secret = "nc-app-password-secret-4321";
        let put_body = serde_json::json!({
            "provider": "nextcloud",
            "endpoint_url": "https://cloud.example.com/remote.php/dav/files/tom",
            "folder_path": "/Lore",
            "enabled": true,
            "credential": secret,
            "piped_instance_url": "https://piped.example.org"
        })
        .to_string();

        let put_resp = send_http(addr, "PUT", "/api/storage/providers", Some(&put_body)).await;
        assert!(put_resp.starts_with("HTTP/1.1 200"));
        assert!(!put_resp.contains(secret));
        assert!(put_resp.contains("••••4321"));
        assert!(put_resp.contains("piped.example.org"));

        let get_resp = send_http(addr, "GET", "/api/storage/providers", None).await;
        assert!(get_resp.starts_with("HTTP/1.1 200"));
        assert!(!get_resp.contains(secret));
        assert!(get_resp.contains("nextcloud"));
        assert!(get_resp.contains("google_drive"));
        assert!(get_resp.contains("onedrive"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&tmp_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let rs_req = serde_json::json!({
            "filename": "main.rs",
            "topic": "Rust ownership",
            "text_preview": "fn main() { let x: Option<i32> = None; println!(\"{}\", x.unwrap()); }",
            "header_hex": ""
        })
        .to_string();
        let rs_resp = send_http(addr, "POST", "/api/review/submission", Some(&rs_req)).await;
        assert!(rs_resp.starts_with("HTTP/1.1 200"));
        assert!(rs_resp.contains("unwrap"));
        assert!(rs_resp.contains("clippy"));
        assert!(rs_resp.contains("\"compiler_tool\":\"rustc\""));
        assert!(rs_resp.contains("\"compiler_passed\":true"));

        let bad_rs_req = serde_json::json!({
            "filename": "broken.rs",
            "topic": "Rust ownership",
            "text_preview": "pub fn broken() { let x: i32 = \"nope\"; }",
            "header_hex": ""
        })
        .to_string();
        let bad_rs_resp =
            send_http(addr, "POST", "/api/review/submission", Some(&bad_rs_req)).await;
        assert!(bad_rs_resp.starts_with("HTTP/1.1 200"));
        assert!(bad_rs_resp.contains("\"compiler_tool\":\"rustc\""));
        assert!(bad_rs_resp.contains("\"compiler_passed\":false"));
        assert!(bad_rs_resp.contains("mismatched types"));

        let pcap_req = serde_json::json!({
            "filename": "trace.bin",
            "topic": "Wireshark",
            "text_preview": "",
            "header_hex": "d4c3b2a102000400"
        })
        .to_string();
        let pcap_resp = send_http(addr, "POST", "/api/review/submission", Some(&pcap_req)).await;
        assert!(pcap_resp.starts_with("HTTP/1.1 200"));
        assert!(pcap_resp.contains("PCAP capture"));
        assert!(pcap_resp.contains("tshark"));

        server.abort();
        let _ = std::fs::remove_file(&tmp_path);
        unsafe {
            std::env::remove_var("LORE_CLOUD_STORAGE_FILE");
        }
    }
}
