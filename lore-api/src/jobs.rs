//! Resumable SQLite single-GPU job queue (LORE-BUILD.md §6).
//!
//! Enforces strict mutual exclusion on the shared GPU:
//! - Never run `CourseGen` (`llama-server`) and `ImageBatch` (`ComfyUI`) concurrently.
//! - On server restart, `resume_interrupted_jobs` resets stale `running` jobs back
//!   to `pending` so overnight batches resume cleanly.

use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    CourseGen,
    ImageBatch,
}

impl JobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            JobKind::CourseGen => "course_gen",
            JobKind::ImageBatch => "image_batch",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "image_batch" => JobKind::ImageBatch,
            _ => JobKind::CourseGen,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    Running,
    Done,
    Failed,
}

impl JobStatus {
    pub fn from_db(s: &str) -> Self {
        match s {
            "running" => JobStatus::Running,
            "done" => JobStatus::Done,
            "failed" => JobStatus::Failed,
            _ => JobStatus::Pending,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct JobRecord {
    pub id: String,
    pub kind: JobKind,
    pub status: JobStatus,
    pub payload: String,
    pub attempts: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Pure GPU exclusivity check: `CourseGen` (llama-server) and `ImageBatch` (ComfyUI)
/// may never run at the same time on the shared GPU.
pub fn can_start_job(candidate_kind: JobKind, active_jobs: &[JobRecord]) -> bool {
    !active_jobs
        .iter()
        .any(|j| j.status == JobStatus::Running && j.kind != candidate_kind)
}

pub async fn ensure_job_table(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS job_queue (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            status TEXT NOT NULL,
            payload TEXT NOT NULL,
            attempts INTEGER NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );",
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Reset any `running` jobs back to `pending` on startup so interrupted work resumes.
pub async fn resume_interrupted_jobs(pool: &SqlitePool, now_ts: i64) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE job_queue SET status = 'pending', updated_at = ? WHERE status = 'running'",
    )
    .bind(now_ts)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

pub async fn enqueue_job(
    pool: &SqlitePool,
    id: &str,
    kind: JobKind,
    payload: &str,
    now_ts: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO job_queue (id, kind, status, payload, attempts, created_at, updated_at)
         VALUES (?, ?, 'pending', ?, 0, ?, ?)",
    )
    .bind(id)
    .bind(kind.as_str())
    .bind(payload)
    .bind(now_ts)
    .bind(now_ts)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_jobs(pool: &SqlitePool) -> Result<Vec<JobRecord>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, kind, status, payload, attempts, created_at, updated_at
         FROM job_queue ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| JobRecord {
            id: r.get("id"),
            kind: JobKind::from_db(&r.get::<String, _>("kind")),
            status: JobStatus::from_db(&r.get::<String, _>("status")),
            payload: r.get("payload"),
            attempts: r.get("attempts"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn gpu_queue_prevents_concurrent_llm_and_comfyui() {
        let running_llm = vec![JobRecord {
            id: "j1".into(),
            kind: JobKind::CourseGen,
            status: JobStatus::Running,
            payload: "{}".into(),
            attempts: 1,
            created_at: 1,
            updated_at: 1,
        }];
        assert!(!can_start_job(JobKind::ImageBatch, &running_llm));
        assert!(can_start_job(JobKind::CourseGen, &running_llm));
    }

    #[tokio::test]
    async fn resume_interrupted_jobs_resets_running_to_pending() {
        let pool = db::init_db("sqlite::memory:").await.unwrap();
        enqueue_job(&pool, "job-1", JobKind::ImageBatch, "{\"batch\":1}", 100)
            .await
            .unwrap();
        sqlx::query("UPDATE job_queue SET status = 'running' WHERE id = 'job-1'")
            .execute(&pool)
            .await
            .unwrap();

        let reset = resume_interrupted_jobs(&pool, 200).await.unwrap();
        assert_eq!(reset, 1);

        let jobs = list_jobs(&pool).await.unwrap();
        assert_eq!(jobs[0].status, JobStatus::Pending);
        assert_eq!(jobs[0].updated_at, 200);
    }
}
