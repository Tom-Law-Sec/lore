//! HTTP route handlers and OpenAPI 3.1 document (`utoipa`).

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use lore_core::{GameState, KitItem, ReviewRating, SrsCard, schedule_review};
use lore_gen::QuarantineEntry;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::time::{SystemTime, UNIX_EPOCH};
use utoipa::{OpenApi, ToSchema};

use crate::ai_providers;
use crate::cloud_storage;
use crate::course_gen;
use crate::db;
use crate::integrations;
use crate::jobs::{self, JobKind, JobRecord};
use crate::sandbox::{
    self, CompilerCheckRequest, CompilerCheckResult, SandboxRequest, SandboxResult,
    TerminalExecRequest, TerminalExecResult, WorkspaceRequest,
};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub review_token: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ReviewRequest {
    pub card_id: String,
    /// Rating: `again`, `hard`, `good`, or `easy`.
    pub rating: String,
}

#[derive(Deserialize)]
pub struct DueQuery {
    pub now_ts: Option<i64>,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Lore API",
        version = "0.1.0",
        description = "Self-hosted, private network-only learning API (Axum + SQLite WAL + FSRS 7.0)."
    ),
    paths(health, openapi_json, get_state, put_state),
    components(schemas(HealthResponse, ReviewRequest))
)]
pub struct ApiDoc;

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LabDefinition {
    pub id: String,
    pub title: String,
    pub target: String,
    pub objective: String,
    pub expected_flag_hint: String,
}

#[derive(Deserialize)]
pub struct LabVerifyRequest {
    pub lab_id: String,
    pub answer: String,
}

#[derive(Serialize)]
pub struct LabVerifyResponse {
    pub passed: bool,
    pub message: String,
}

fn seed_labs() -> Vec<LabDefinition> {
    vec![
        LabDefinition {
            id: "lab-wireshark-http".into(),
            title: "Wireshark HTTP filter".into(),
            target: "local-pcap://sample-http.pcap".into(),
            objective: "Filter traffic matching TCP destination or source port 80.".into(),
            expected_flag_hint: "tcp.port == 80".into(),
        },
        LabDefinition {
            id: "lab-juiceshop-local".into(),
            title: "OWASP Juice Shop (disposable)".into(),
            target: "http://127.0.0.1:3000 (isolated lab network only)".into(),
            objective: "Identify the missing parameter binding vulnerability in the login query."
                .into(),
            expected_flag_hint: "parameterized query".into(),
        },
        LabDefinition {
            id: "lab-dvwa-local".into(),
            title: "DVWA Reflected XSS (disposable)".into(),
            target: "http://127.0.0.1:8081 (isolated lab network only)".into(),
            objective: "Name the output defence that stops script injection.".into(),
            expected_flag_hint: "html escaping".into(),
        },
    ]
}

pub fn build_router(pool: SqlitePool) -> Router {
    build_router_with_token(pool, integrations::load_review_token())
}

pub fn build_router_with_token(pool: SqlitePool, review_token: Option<String>) -> Router {
    let state = AppState { pool, review_token };
    Router::new()
        .route("/health", get(health))
        .route("/api/openapi.json", get(openapi_json))
        .route(
            "/api/courses/{course_id}/materials",
            post(course_gen::more_materials),
        )
        .route("/api/courses", get(course_gen::list_courses))
        .route(
            "/api/courses/generate",
            post(course_gen::post_generate_course),
        )
        .route(
            "/api/courses/jobs/{job_id}",
            get(course_gen::get_course_job),
        )
        .route(
            "/api/courses/{course_id}",
            get(course_gen::get_course)
                .put(course_gen::edit_course)
                .delete(course_gen::delete_course),
        )
        .route(
            "/api/courses/{course_id}/units/{unit_id}/retry",
            post(course_gen::post_retry_unit),
        )
        .route(
            "/api/courses/{course_id}/revise",
            post(course_gen::post_revise_course),
        )
        .route(
            "/api/progress",
            get(crate::progress::read).put(crate::progress::write),
        )
        .route("/api/state", get(get_state).put(put_state))
        .route("/api/srs/due", get(get_due_cards))
        .route("/api/srs/review", post(submit_review))
        .route("/api/kit/{course_id}", get(get_kit))
        .route("/api/admin/quarantine", get(get_quarantine))
        .route("/api/review/practical", post(ai_providers::post_practical))
        .route("/api/sandbox/run", post(post_sandbox_run))
        .route("/api/sandbox/analyze", post(post_sandbox_analyze))
        .route("/api/terminal/exec", post(post_terminal_exec))
        .route("/api/labs/workspace", post(post_labs_workspace))
        .route("/api/jobs", get(get_jobs).post(post_job))
        .route("/api/labs", get(get_labs))
        .route("/api/labs/verify", post(post_lab_verify))
        .route(
            "/api/integrations/activity/daily",
            get(integrations::activity_daily),
        )
        .route(
            "/api/integrations/review/progress",
            get(integrations::review_progress),
        )
        .route(
            "/api/integrations/review/quiz-me",
            post(integrations::review_quiz_me),
        )
        .route(
            "/api/ai/providers",
            get(ai_providers::get_providers).put(ai_providers::put_providers),
        )
        .route("/api/ai/refine", post(ai_providers::post_refine))
        .route(
            "/api/illustrations",
            get(crate::illustrations::available).post(crate::illustrations::render),
        )
        .route("/api/newpipe/{id}/{part}", get(crate::newpipe::media))
        .route("/api/speech", post(crate::speech::speech))
        .route("/api/call", post(crate::call::call))
        .route("/api/word-art", post(crate::word_art::draw))
        .route("/api/ai/tutor", post(ai_providers::post_tutor))
        .route("/api/ai/study", post(crate::study::turn))
        .route(
            "/api/study/pdf",
            post(crate::study_pdf::extract)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route("/api/ai/accounts/{id}", post(crate::accounts::handle))
        .route("/api/ai/team", get(crate::team::get).put(crate::team::save))
        .route("/api/ai/team/test", post(crate::team::test))
        .route("/api/ai/test", post(ai_providers::post_test))
        .route("/api/ai/models", get(ai_providers::get_ai_models))
        .route(
            "/api/storage/providers",
            get(cloud_storage::get_storage_providers).put(cloud_storage::put_storage_providers),
        )
        .route("/api/storage/test", post(cloud_storage::post_storage_test))
        .route(
            "/api/review/submission",
            post(cloud_storage::post_review_submission),
        )
        .with_state(state)
}

#[utoipa::path(get, path = "/health", responses((status = 200, body = HealthResponse)))]
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        service: "lore-api".into(),
    })
}

#[utoipa::path(get, path = "/api/openapi.json", responses((status = 200, description = "OpenAPI JSON")))]
async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[utoipa::path(get, path = "/api/state", responses((status = 200, description = "Current game state")))]
async fn get_state(State(state): State<AppState>) -> Result<Json<GameState>, StatusCode> {
    db::load_state(&state.pool)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

#[utoipa::path(
    put,
    path = "/api/state",
    request_body(content = inline(serde_json::Value), description = "Serialized GameState JSON"),
    responses((status = 200, description = "Updated game state"))
)]
async fn put_state(
    State(state): State<AppState>,
    Json(payload): Json<GameState>,
) -> Result<Json<GameState>, StatusCode> {
    db::save_state(&state.pool, &payload, now_unix_secs())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(payload))
}

async fn get_due_cards(
    State(state): State<AppState>,
    Query(q): Query<DueQuery>,
) -> Result<Json<Vec<SrsCard>>, StatusCode> {
    let ts = q.now_ts.unwrap_or_else(now_unix_secs);
    db::load_due_cards(&state.pool, ts)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn submit_review(
    State(state): State<AppState>,
    Json(req): Json<ReviewRequest>,
) -> Result<Json<SrsCard>, StatusCode> {
    let rating = match req.rating.to_lowercase().as_str() {
        "again" => ReviewRating::Again,
        "hard" => ReviewRating::Hard,
        "good" => ReviewRating::Good,
        "easy" => ReviewRating::Easy,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let card = db::load_card(&state.pool, &req.card_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    let (updated, log) = schedule_review(&card, rating, now_unix_secs());
    let failed = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let mut tx = state.pool.begin().await.map_err(failed)?;
    db::save_card(&mut *tx, &updated).await.map_err(failed)?;
    db::append_review_log(&mut *tx, &log)
        .await
        .map_err(failed)?;
    tx.commit().await.map_err(failed)?;
    Ok(Json(updated))
}

async fn get_kit(
    State(state): State<AppState>,
    Path(course_id): Path<String>,
) -> Result<Json<Vec<KitItem>>, StatusCode> {
    db::load_kit_items(&state.pool, &course_id)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn get_quarantine(
    State(state): State<AppState>,
) -> Result<Json<Vec<QuarantineEntry>>, StatusCode> {
    db::load_quarantine(&state.pool)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn post_sandbox_run(Json(req): Json<SandboxRequest>) -> Json<SandboxResult> {
    Json(sandbox::run_sandbox(&req).await)
}

async fn post_sandbox_analyze(
    Json(req): Json<CompilerCheckRequest>,
) -> Result<Json<Option<CompilerCheckResult>>, StatusCode> {
    Ok(Json(
        sandbox::analyze_source_code(&req.filename, &req.code).await,
    ))
}

async fn post_terminal_exec(Json(req): Json<TerminalExecRequest>) -> Json<TerminalExecResult> {
    Json(sandbox::exec_terminal_command(&req).await)
}

async fn post_labs_workspace(
    Json(req): Json<WorkspaceRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    match sandbox::ensure_lab_workspace(&req) {
        Ok(ws) => Ok((
            StatusCode::OK,
            Json(serde_json::to_value(ws).unwrap_or_default()),
        )),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )),
    }
}

#[derive(Deserialize)]
pub struct EnqueueJobRequest {
    pub id: String,
    pub kind: JobKind,
    pub payload: String,
}

async fn get_jobs(State(state): State<AppState>) -> Result<Json<Vec<JobRecord>>, StatusCode> {
    jobs::list_jobs(&state.pool)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn post_job(
    State(state): State<AppState>,
    Json(req): Json<EnqueueJobRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    let active = jobs::list_jobs(&state.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !jobs::can_start_job(req.kind, &active) {
        return Ok((
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "conflicting GPU job currently running" })),
        ));
    }
    jobs::enqueue_job(
        &state.pool,
        &req.id,
        req.kind,
        &req.payload,
        now_unix_secs(),
    )
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "id": req.id, "status": "pending" })),
    ))
}

async fn get_labs() -> Json<Vec<LabDefinition>> {
    Json(seed_labs())
}

async fn post_lab_verify(Json(req): Json<LabVerifyRequest>) -> Json<LabVerifyResponse> {
    let norm = req.answer.trim().to_lowercase();
    let passed = match req.lab_id.as_str() {
        "lab-wireshark-http" => norm.replace(' ', "") == "tcp.port==80",
        "lab-juiceshop-local" => norm.contains("parameter") || norm.contains("prepared"),
        "lab-dvwa-local" => norm.contains("escap") || norm.contains("encod"),
        _ => false,
    };
    let message = if passed {
        "Correct. Lore checked your written answer, not a running lab.".into()
    } else {
        "Not quite — check the lab objective and try again.".into()
    };
    Json(LabVerifyResponse { passed, message })
}
