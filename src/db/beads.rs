//! Bead CRUD operations against Postgres.

use sqlx::PgPool;
use crate::models::bead::{Bead, BeadRow, BeadSummary};

/// Insert or update a bead. Called on every state change.
pub async fn upsert_bead(pool: &PgPool, bead: &Bead) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO beads (
            id, run_id, name, category, status,
            started_at, completed_at, duration_sec,
            input_summary, output_summary, error, metadata
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        ON CONFLICT (id) DO UPDATE SET
            status = EXCLUDED.status,
            started_at = EXCLUDED.started_at,
            completed_at = EXCLUDED.completed_at,
            duration_sec = EXCLUDED.duration_sec,
            output_summary = EXCLUDED.output_summary,
            error = EXCLUDED.error,
            metadata = EXCLUDED.metadata,
            updated_at = now()
        "#,
    )
    .bind(&bead.id)
    .bind(&bead.run_id)
    .bind(&bead.name)
    .bind(&bead.category)
    .bind(bead.status.to_string())
    .bind(bead.started_at)
    .bind(bead.completed_at)
    .bind(bead.duration_sec)
    .bind(&bead.input_summary)
    .bind(&bead.output_summary)
    .bind(&bead.error)
    .bind(&bead.metadata)
    .execute(pool)
    .await?;

    Ok(())
}

/// Fetch all beads for a pipeline run, ordered by creation time.
pub async fn get_beads_for_run(pool: &PgPool, run_id: &str) -> anyhow::Result<Vec<BeadRow>> {
    let rows = sqlx::query_as::<_, BeadRow>(
        "SELECT * FROM beads WHERE run_id = $1 ORDER BY created_at ASC",
    )
    .bind(run_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

/// Fetch a single bead by ID.
pub async fn get_bead(pool: &PgPool, bead_id: &str) -> anyhow::Result<Option<BeadRow>> {
    let row = sqlx::query_as::<_, BeadRow>(
        "SELECT * FROM beads WHERE id = $1",
    )
    .bind(bead_id)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// Fetch beads filtered by status, optionally scoped to a run.
pub async fn get_beads_by_status(
    pool: &PgPool,
    status: &str,
    run_id: Option<&str>,
) -> anyhow::Result<Vec<BeadRow>> {
    let rows = if let Some(rid) = run_id {
        sqlx::query_as::<_, BeadRow>(
            "SELECT * FROM beads WHERE status = $1 AND run_id = $2 ORDER BY created_at ASC",
        )
        .bind(status)
        .bind(rid)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, BeadRow>(
            "SELECT * FROM beads WHERE status = $1 ORDER BY created_at DESC LIMIT 100",
        )
        .bind(status)
        .fetch_all(pool)
        .await?
    };

    Ok(rows)
}

/// Fetch beads filtered by category.
pub async fn get_beads_by_category(
    pool: &PgPool,
    category: &str,
    run_id: Option<&str>,
) -> anyhow::Result<Vec<BeadRow>> {
    let rows = if let Some(rid) = run_id {
        sqlx::query_as::<_, BeadRow>(
            "SELECT * FROM beads WHERE category = $1 AND run_id = $2 ORDER BY created_at ASC",
        )
        .bind(category)
        .bind(rid)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, BeadRow>(
            "SELECT * FROM beads WHERE category = $1 ORDER BY created_at DESC LIMIT 100",
        )
        .bind(category)
        .fetch_all(pool)
        .await?
    };

    Ok(rows)
}

/// Get an aggregate summary of beads for a run.
pub async fn get_bead_summary(pool: &PgPool, run_id: &str) -> anyhow::Result<BeadSummary> {
    let row = sqlx::query_as::<_, BeadSummaryRow>(
        r#"
        SELECT
            count(*) as total_beads,
            count(*) FILTER (WHERE status = 'completed') as completed,
            count(*) FILTER (WHERE status = 'failed') as failed,
            count(*) FILTER (WHERE status = 'running') as running,
            count(*) FILTER (WHERE status = 'pending') as pending,
            count(*) FILTER (WHERE status = 'skipped') as skipped,
            coalesce(sum(duration_sec), 0) as total_duration_sec
        FROM beads WHERE run_id = $1
        "#,
    )
    .bind(run_id)
    .fetch_one(pool)
    .await?;

    Ok(BeadSummary {
        total_beads: row.total_beads.unwrap_or(0),
        completed: row.completed.unwrap_or(0),
        failed: row.failed.unwrap_or(0),
        running: row.running.unwrap_or(0),
        pending: row.pending.unwrap_or(0),
        skipped: row.skipped.unwrap_or(0),
        total_duration_sec: row.total_duration_sec.unwrap_or(0.0),
    })
}

#[derive(sqlx::FromRow)]
struct BeadSummaryRow {
    total_beads: Option<i64>,
    completed: Option<i64>,
    failed: Option<i64>,
    running: Option<i64>,
    pending: Option<i64>,
    skipped: Option<i64>,
    total_duration_sec: Option<f64>,
}
