//! One learner per Lore instance, matching /api/state. Compare-and-swap prevents
//! a stale tab from overwriting a newer lesson. Receipts make lost replies safe.
use crate::{db, routes::AppState};
use axum::{Json, extract::State, http::StatusCode};
use lore_core::{GameState, SrsCard};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Default)]
pub struct Progress {
    game: GameState,
    deck: Vec<SrsCard>,
    watched: BTreeSet<String>,
    active: String,
    checkpoints: BTreeMap<String, (usize, usize, usize)>,
    #[serde(default)]
    clips: BTreeMap<String, (u32, u64)>,
    /// Attempt ID -> (course, topic, correct, confidence, time). Never includes submitted work.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    study: BTreeMap<String, (String, String, bool, u8, u64)>,
}

#[derive(Serialize)]
pub struct Snapshot {
    revision: i64,
    data: Progress,
}
#[derive(Deserialize)]
pub struct Change {
    revision: i64,
    mutation: String,
    data: Progress,
}

const ERROR: StatusCode = StatusCode::INTERNAL_SERVER_ERROR;

pub async fn read(
    State(s): State<AppState>,
) -> Result<([(&'static str, &'static str); 1], Json<Snapshot>), StatusCode> {
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT revision,payload FROM learner_progress WHERE id=1")
            .fetch_optional(&s.pool)
            .await
            .map_err(|_| ERROR)?;
    let snapshot = if let Some((revision, raw)) = row {
        Snapshot {
            revision,
            data: serde_json::from_str(&raw).map_err(|_| ERROR)?,
        }
    } else {
        Snapshot {
            revision: 0,
            data: Progress {
                game: db::load_state(&s.pool).await.map_err(|_| ERROR)?,
                ..Progress::default()
            },
        }
    };
    Ok(([("cache-control", "private, no-store")], Json(snapshot)))
}

pub async fn write(
    State(s): State<AppState>,
    Json(c): Json<Change>,
) -> Result<StatusCode, StatusCode> {
    if c.mutation.len() != 32
        || c.data.study.len() > 200
        || c.data
            .study
            .iter()
            .any(|(id, (course, topic, _, confidence, _))| {
                id.len() > 64
                    || course.len() > 512
                    || topic.chars().count() > 350
                    || *confidence > 100
            })
        || !c.mutation.bytes().all(|b| b.is_ascii_hexdigit())
        || !(0..i64::MAX).contains(&c.revision)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let raw = serde_json::to_string(&c.data).map_err(|_| ERROR)?;
    let game = serde_json::to_string(&c.data.game).map_err(|_| ERROR)?;
    let mut tx = s.pool.begin().await.map_err(|_| ERROR)?;
    let inserted =
        sqlx::query("INSERT OR IGNORE INTO progress_receipts(mutation,revision) VALUES (?,?)")
            .bind(c.mutation)
            .bind(c.revision + 1)
            .execute(&mut *tx)
            .await
            .map_err(|_| ERROR)?;
    if inserted.rows_affected() == 0 {
        return Ok(StatusCode::NO_CONTENT);
    }
    let updated = sqlx::query(
        "INSERT INTO learner_progress(id,revision,payload)
        SELECT 1,?,? WHERE ?=COALESCE((SELECT revision FROM learner_progress WHERE id=1),0)
        ON CONFLICT(id) DO UPDATE SET revision=excluded.revision,payload=excluded.payload",
    )
    .bind(c.revision + 1)
    .bind(raw)
    .bind(c.revision)
    .execute(&mut *tx)
    .await
    .map_err(|_| ERROR)?;
    if updated.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    sqlx::query(
        "INSERT INTO game_state(id,json,updated_at) VALUES (1,?,unixepoch())
                 ON CONFLICT(id) DO UPDATE SET json=excluded.json,updated_at=excluded.updated_at",
    )
    .bind(game)
    .execute(&mut *tx)
    .await
    .map_err(|_| ERROR)?;
    tx.commit().await.map_err(|_| ERROR)?;
    Ok(StatusCode::NO_CONTENT)
}

#[tokio::test]
async fn stale_device_conflicts_and_replayed_write_is_idempotent() {
    let s = AppState {
        pool: db::init_db("sqlite::memory:").await.unwrap(),
        review_token: None,
    };
    let submit = |revision, letter: &str, xp| {
        write(
            State(s.clone()),
            Json(Change {
                revision,
                mutation: letter.repeat(32),
                data: Progress {
                    game: GameState {
                        xp,
                        ..GameState::default()
                    },
                    ..Progress::default()
                },
            }),
        )
    };
    assert_eq!(submit(0, "a", 20).await, Ok(StatusCode::NO_CONTENT));
    assert_eq!(submit(0, "b", 30).await, Err(StatusCode::CONFLICT));
    assert_eq!(submit(1, "b", 50).await, Ok(StatusCode::NO_CONTENT));
    assert_eq!(submit(0, "a", 20).await, Ok(StatusCode::NO_CONTENT));
    let (_, Json(result)) = read(State(s.clone())).await.unwrap();
    assert_eq!((result.revision, result.data.game.xp), (2, 50));
    assert_eq!(db::load_state(&s.pool).await.unwrap().xp, 50);
}
