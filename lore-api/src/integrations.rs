//! Activity & review read-only + "quiz me" integrations (LORE-BUILD.md §16).
//!
//! - `GET /api/integrations/activity/daily` — daily learning minutes & XP for Activity's
//!   habit heatmap (loopback / private network only).
//! - `GET /api/integrations/review/progress` & `POST /api/integrations/review/quiz-me`
//!   — protected by a scoped bearer token (`LORE_REVIEW_TOKEN` env var or
//!   `~/.config/lore/review.token`). Fails closed (`401 Unauthorized`) if no token
//!   is configured or the header doesn't match.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use lore_core::{Difficulty, SourceCitation, SourcedQuestion, course, generate_quiz, london_date};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db;
use crate::routes::AppState;

/// Load optional Review scoped bearer token from env or `~/.config/lore/review.token`.
pub fn load_review_token() -> Option<String> {
    if let Ok(tok) = std::env::var("LORE_REVIEW_TOKEN") {
        let t = tok.trim().to_string();
        if !t.is_empty() {
            return Some(t);
        }
    }
    let home = std::env::var("HOME").ok()?;
    let path = format!("{home}/.config/lore/review.token");
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Constant-time-ish equality check over UTF-8 bytes to avoid early returns on prefix matches.
fn token_matches(expected: &str, provided: &str) -> bool {
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn authorize_review(headers: &HeaderMap, configured: Option<&str>) -> Result<(), StatusCode> {
    let expected = configured
        .filter(|s| !s.is_empty())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let raw = headers
        .get("x-lore-integration")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let provided = raw
        .strip_prefix("Bearer ")
        .ok_or(StatusCode::UNAUTHORIZED)?
        .trim();
    if token_matches(expected, provided) {
        Ok(())
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct ActivityDailySummary {
    pub date_london: String,
    pub xp: u32,
    pub daily_xp: u32,
    pub lessons_today: u32,
    pub estimated_minutes: u32,
    pub streak: u32,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct ReviewProgressSummary {
    pub date_london: String,
    pub streak: u32,
    pub xp: u32,
    pub daily_xp: u32,
    pub completed_lessons: usize,
    pub due_reviews: usize,
}

#[derive(Deserialize, Default)]
pub struct QuizMeRequest {
    pub difficulty: Option<String>,
}

#[derive(Serialize)]
pub struct QuizMeResponse {
    pub question: SourcedQuestion,
    pub source: SourceCitation,
}

pub async fn activity_daily(
    State(state): State<AppState>,
) -> Result<Json<ActivityDailySummary>, StatusCode> {
    let gs = db::load_state(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let date_london = london_date(now_unix_secs()).to_iso();
    // Estimate ~5 minutes per completed lesson (LORE-BUILD.md §4).
    let estimated_minutes = gs.daily_lessons * 5;
    Ok(Json(ActivityDailySummary {
        date_london,
        xp: gs.xp,
        daily_xp: gs.daily_xp,
        lessons_today: gs.daily_lessons,
        estimated_minutes,
        streak: gs.streak,
    }))
}

pub async fn review_progress(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ReviewProgressSummary>, StatusCode> {
    authorize_review(&headers, state.review_token.as_deref())?;
    let gs = db::load_state(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let now = now_unix_secs();
    let due = db::load_due_cards(&state.pool, now)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(ReviewProgressSummary {
        date_london: london_date(now).to_iso(),
        streak: gs.streak,
        xp: gs.xp,
        daily_xp: gs.daily_xp,
        completed_lessons: gs.completed_lessons.len(),
        due_reviews: due.len(),
    }))
}

pub async fn review_quiz_me(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Option<Json<QuizMeRequest>>,
) -> Result<Json<QuizMeResponse>, StatusCode> {
    authorize_review(&headers, state.review_token.as_deref())?;
    let diff = match payload
        .and_then(|p| p.difficulty.clone())
        .unwrap_or_default()
        .to_lowercase()
        .as_str()
    {
        "hard" => Difficulty::Hard,
        "easy" => Difficulty::Easy,
        _ => Difficulty::Medium,
    };
    let quiz = generate_quiz(&course(), 1, diff);
    let q = quiz
        .questions
        .into_iter()
        .next()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let src = q.source.clone();
    Ok(Json(QuizMeResponse {
        question: q,
        source: src,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::build_router_with_token;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn http_call(
        addr: std::net::SocketAddr,
        method: &str,
        path: &str,
        bearer: Option<&str>,
        body: Option<&str>,
    ) -> String {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let auth = bearer
            .map(|t| format!("X-Lore-Integration: Bearer {t}\r\n"))
            .unwrap_or_default();
        let body_bytes = body.unwrap_or("");
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body_bytes}",
            body_bytes.len()
        );
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = String::new();
        stream.read_to_string(&mut buf).await.unwrap();
        buf
    }

    #[tokio::test]
    async fn activity_and_review_integrations_enforce_scoped_token() {
        let pool = db::init_db("sqlite::memory:").await.unwrap();
        let app = build_router_with_token(pool, Some("test-review-secret".into()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            axum::serve(listener, app).await.ok();
        });

        let activity = http_call(addr, "GET", "/api/integrations/activity/daily", None, None).await;
        assert!(activity.starts_with("HTTP/1.1 200"));
        assert!(activity.contains("estimated_minutes"));

        let no_auth = http_call(addr, "GET", "/api/integrations/review/progress", None, None).await;
        assert!(no_auth.starts_with("HTTP/1.1 401"));

        let bad_auth = http_call(
            addr,
            "GET",
            "/api/integrations/review/progress",
            Some("wrong-token"),
            None,
        )
        .await;
        assert!(bad_auth.starts_with("HTTP/1.1 401"));

        let ok_prog = http_call(
            addr,
            "GET",
            "/api/integrations/review/progress",
            Some("test-review-secret"),
            None,
        )
        .await;
        assert!(ok_prog.starts_with("HTTP/1.1 200"));
        assert!(ok_prog.contains("due_reviews"));

        let ok_quiz = http_call(
            addr,
            "POST",
            "/api/integrations/review/quiz-me",
            Some("test-review-secret"),
            Some(r#"{"difficulty":"hard"}"#),
        )
        .await;
        assert!(ok_quiz.starts_with("HTTP/1.1 200"));
        assert!(ok_quiz.contains("src-"));

        srv.abort();
    }
}
