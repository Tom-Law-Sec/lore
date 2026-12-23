//! SQLite WAL database setup and persistence helpers for `lore-api`.

use lore_core::{
    GameState, KitItem, ReviewLogEntry, SrsCard, generate_flashcards, seed_kit_registry,
};
use lore_gen::QuarantineEntry;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::str::FromStr;

/// Open a SQLite database (file or `sqlite::memory:`), enable WAL mode, and run
/// idempotent schema migrations.
pub async fn init_db(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    // WAL with NORMAL stays consistent after a crash and avoids an fsync per write.
    let opts = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal);
    let max_conns = if database_url.contains("memory") {
        1
    } else {
        4
    };
    let pool = SqlitePoolOptions::new()
        .max_connections(max_conns)
        .connect_with(opts)
        .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS learner_progress (
            id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL, payload TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS progress_receipts (mutation TEXT PRIMARY KEY, revision INTEGER NOT NULL)")
        .execute(&pool).await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS game_state (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            json TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );",
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS srs_cards (
            card_id TEXT PRIMARY KEY,
            due_ts INTEGER NOT NULL,
            json TEXT NOT NULL
        );",
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS review_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            card_id TEXT NOT NULL,
            reviewed_ts INTEGER NOT NULL,
            json TEXT NOT NULL
        );",
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS download_registry (
            id TEXT PRIMARY KEY,
            course_id TEXT NOT NULL,
            status TEXT NOT NULL,
            json TEXT NOT NULL
        );",
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS quarantine_items (
            item_id TEXT PRIMARY KEY,
            attempts INTEGER NOT NULL,
            json TEXT NOT NULL
        );",
    )
    .execute(&pool)
    .await?;

    for index in [
        "CREATE INDEX IF NOT EXISTS srs_cards_due ON srs_cards(due_ts)",
        "CREATE INDEX IF NOT EXISTS download_registry_course ON download_registry(course_id)",
    ] {
        sqlx::query(index).execute(&pool).await?;
    }

    crate::jobs::ensure_job_table(&pool).await?;
    crate::jobs::resume_interrupted_jobs(&pool, 0).await?;
    crate::ai_providers::ensure_table(&pool).await?;
    crate::cloud_storage::ensure_table(&pool).await?;
    crate::word_art::ensure_table(&pool).await?;
    crate::course_gen::ensure_tables(&pool).await?;

    seed_defaults(&pool).await?;
    Ok(pool)
}

async fn seed_defaults(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM srs_cards")
        .fetch_one(pool)
        .await?;
    if count.0 == 0 {
        let now = 1_797_700_000;
        for (card, _) in generate_flashcards(now) {
            save_card(pool, &card).await?;
        }
    }

    let reg_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM download_registry")
        .fetch_one(pool)
        .await?;
    if reg_count.0 == 0 {
        for cid in ["wireshark", "japanese", "rust-ownership"] {
            for item in seed_kit_registry(cid) {
                let json = serde_json::to_string(&item).unwrap_or_default();
                let status = format!("{:?}", item.status).to_lowercase();
                sqlx::query(
                    "INSERT OR IGNORE INTO download_registry (id, course_id, status, json) VALUES (?, ?, ?, ?)",
                )
                .bind(&item.id)
                .bind(&item.course_id)
                .bind(&status)
                .bind(&json)
                .execute(pool)
                .await?;
            }
        }
    }

    Ok(())
}

pub async fn load_state(pool: &SqlitePool) -> Result<GameState, sqlx::Error> {
    let row = sqlx::query("SELECT json FROM game_state WHERE id = 1")
        .fetch_optional(pool)
        .await?;
    Ok(row
        .and_then(|r| serde_json::from_str(&r.get::<String, _>("json")).ok())
        .unwrap_or_default())
}

pub async fn save_state(
    pool: &SqlitePool,
    state: &GameState,
    now_ts: i64,
) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(state).unwrap_or_default();
    sqlx::query(
        "INSERT INTO game_state (id, json, updated_at) VALUES (1, ?, ?)
         ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
    )
    .bind(json)
    .bind(now_ts)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn load_card(pool: &SqlitePool, card_id: &str) -> Result<Option<SrsCard>, sqlx::Error> {
    let row = sqlx::query("SELECT json FROM srs_cards WHERE card_id = ?")
        .bind(card_id)
        .fetch_optional(pool)
        .await?;
    Ok(row.and_then(|r| serde_json::from_str(&r.get::<String, _>("json")).ok()))
}

pub async fn save_card(
    db: impl sqlx::SqliteExecutor<'_>,
    card: &SrsCard,
) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(card).unwrap_or_default();
    sqlx::query(
        "INSERT INTO srs_cards (card_id, due_ts, json) VALUES (?, ?, ?)
         ON CONFLICT(card_id) DO UPDATE SET due_ts = excluded.due_ts, json = excluded.json",
    )
    .bind(&card.card_id)
    .bind(card.due_ts)
    .bind(json)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn append_review_log(
    db: impl sqlx::SqliteExecutor<'_>,
    entry: &ReviewLogEntry,
) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(entry).unwrap_or_default();
    sqlx::query("INSERT INTO review_log (card_id, reviewed_ts, json) VALUES (?, ?, ?)")
        .bind(&entry.card_id)
        .bind(entry.reviewed_ts)
        .bind(json)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn load_due_cards(pool: &SqlitePool, now_ts: i64) -> Result<Vec<SrsCard>, sqlx::Error> {
    let rows = sqlx::query("SELECT json FROM srs_cards WHERE due_ts <= ? ORDER BY due_ts ASC")
        .bind(now_ts)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| serde_json::from_str(&r.get::<String, _>("json")).ok())
        .collect())
}

pub async fn load_kit_items(
    pool: &SqlitePool,
    course_id: &str,
) -> Result<Vec<KitItem>, sqlx::Error> {
    let rows = sqlx::query("SELECT json FROM download_registry WHERE course_id = ?")
        .bind(course_id)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| serde_json::from_str(&r.get::<String, _>("json")).ok())
        .collect())
}

pub async fn load_quarantine(pool: &SqlitePool) -> Result<Vec<QuarantineEntry>, sqlx::Error> {
    let rows = sqlx::query("SELECT json FROM quarantine_items")
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| serde_json::from_str(&r.get::<String, _>("json")).ok())
        .collect())
}
