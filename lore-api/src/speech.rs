//! Optional single-user voice engine. Never forward a learner recording to a cloud provider.
use axum::{Json, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Deserialize)]
pub struct Request {
    text: String,
    lang: String,
    audio: Option<String>,
    slow: Option<bool>,
    /// Transcribe what was said, with no phrase to compare against.
    free: Option<bool>,
}
pub async fn speech(
    Json(req): Json<Request>,
) -> Result<([(&'static str, &'static str); 1], Json<Value>), StatusCode> {
    if std::env::var("LORE_VOICE").as_deref() != Ok("1") {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    if req.text.trim().is_empty()
        || req.text.chars().count() > 500
        // Two letters, plus "yue" for Cantonese.
        || !(2..=3).contains(&req.lang.len())
        || !req.lang.bytes().all(|b| b.is_ascii_lowercase())
        || req
            .audio
            .as_ref()
            .is_some_and(|s| s.len() > 660000 || req.text.chars().count() > 160)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    static VOICE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = VOICE
        .try_lock()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let reply=reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(90)).build().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?
        .post("http://127.0.0.1:18879/practice")
        .json(&json!({"text":req.text,"lang":req.lang,"audio":req.audio,"slow":req.slow.unwrap_or(false),"free":req.free.unwrap_or(false)}))
        .send().await.map_err(|_|StatusCode::BAD_GATEWAY)?;
    if !reply.status().is_success() {
        return Err(StatusCode::BAD_GATEWAY);
    }
    let output = reply.json().await.map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(([("cache-control", "no-store")], Json(output)))
}
