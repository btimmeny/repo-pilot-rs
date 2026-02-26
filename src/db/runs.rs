//! Pipeline run CRUD operations against Postgres.

use sqlx::PgPool;
use crate::models::pipeline::PipelineRunRow;

/// Insert or update a pipeline run record.
pub async fn upsert_pipeline_run(
    pool: &PgPool,
    run_id: &str,
    target_repo: &str,
    branch_name: &str,
    status: &str,
    started_at: Option<&str>,
    completed_at: Option<&str>,
    duration_sec: Option<f64>,
    error: Option<&str>,
    improvements: &serde_json::Value,
    code_changes: &serde_json::Value,
    review: &serde_json::Value,
    test_results: &serde_json::Value,
    merge_result: &serde_json::Value,
    docs_updated: &serde_json::Value,
    repo_analysis: &serde_json::Value,
    log_file: &str,
) -> anyhow::Result<()> {
    let started: Option<chrono::DateTime<chrono::Utc>> =
        started_at.and_then(|s| s.parse().ok());
    let completed: Option<chrono::DateTime<chrono::Utc>> =
        completed_at.and_then(|s| s.parse().ok());

    sqlx::query(
        r#"
        INSERT INTO pipeline_runs (
            run_id, target_repo, branch_name, status,
            started_at, completed_at, duration_sec, error,
            improvements, code_changes, review, test_results,
            merge_result, docs_updated, repo_analysis, log_file
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
        ON CONFLICT (run_id) DO UPDATE SET
            status = EXCLUDED.status,
            completed_at = EXCLUDED.completed_at,
            duration_sec = EXCLUDED.duration_sec,
            error = EXCLUDED.error,
            improvements = EXCLUDED.improvements,
            code_changes = EXCLUDED.code_changes,
            review = EXCLUDED.review,
            test_results = EXCLUDED.test_results,
            merge_result = EXCLUDED.merge_result,
            docs_updated = EXCLUDED.docs_updated,
            repo_analysis = EXCLUDED.repo_analysis,
            log_file = EXCLUDED.log_file
        "#,
    )
    .bind(run_id)
    .bind(target_repo)
    .bind(branch_name)
    .bind(status)
    .bind(started)
    .bind(completed)
    .bind(duration_sec)
    .bind(error)
    .bind(improvements)
    .bind(code_changes)
    .bind(review)
    .bind(test_results)
    .bind(merge_result)
    .bind(docs_updated)
    .bind(repo_analysis)
    .bind(log_file)
    .execute(pool)
    .await?;

    Ok(())
}

/// Fetch a pipeline run by ID.
pub async fn get_pipeline_run(pool: &PgPool, run_id: &str) -> anyhow::Result<Option<PipelineRunRow>> {
    let row = sqlx::query_as::<_, PipelineRunRow>(
        "SELECT * FROM pipeline_runs WHERE run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// List pipeline runs, newest first.
pub async fn list_pipeline_runs(
    pool: &PgPool,
    limit: i64,
    status: Option<&str>,
) -> anyhow::Result<Vec<PipelineRunRow>> {
    let rows = if let Some(s) = status {
        sqlx::query_as::<_, PipelineRunRow>(
            "SELECT * FROM pipeline_runs WHERE status = $1 ORDER BY created_at DESC LIMIT $2",
        )
        .bind(s)
        .bind(limit)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, PipelineRunRow>(
            "SELECT * FROM pipeline_runs ORDER BY created_at DESC LIMIT $1",
        )
        .bind(limit)
        .fetch_all(pool)
        .await?
    };

    Ok(rows)
}
