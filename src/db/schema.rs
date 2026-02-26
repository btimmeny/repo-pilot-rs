//! Database schema initialization.

use sqlx::PgPool;

/// Create all tables if they don't exist.
pub async fn create_tables(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS pipeline_runs (
            run_id          TEXT PRIMARY KEY,
            target_repo     TEXT NOT NULL,
            branch_name     TEXT,
            status          TEXT NOT NULL DEFAULT 'pending',
            started_at      TIMESTAMPTZ,
            completed_at    TIMESTAMPTZ,
            duration_sec    DOUBLE PRECISION,
            error           TEXT,
            improvements    JSONB DEFAULT '[]'::jsonb,
            code_changes    JSONB DEFAULT '[]'::jsonb,
            review          JSONB DEFAULT '{}'::jsonb,
            test_results    JSONB DEFAULT '[]'::jsonb,
            merge_result    JSONB DEFAULT '{}'::jsonb,
            docs_updated    JSONB DEFAULT '[]'::jsonb,
            repo_analysis   JSONB DEFAULT '{}'::jsonb,
            log_file        TEXT,
            created_at      TIMESTAMPTZ DEFAULT now()
        );

        CREATE TABLE IF NOT EXISTS beads (
            id              TEXT PRIMARY KEY,
            run_id          TEXT NOT NULL REFERENCES pipeline_runs(run_id) ON DELETE CASCADE,
            name            TEXT NOT NULL,
            category        TEXT NOT NULL,
            status          TEXT NOT NULL DEFAULT 'pending',
            started_at      TIMESTAMPTZ,
            completed_at    TIMESTAMPTZ,
            duration_sec    DOUBLE PRECISION,
            input_summary   TEXT DEFAULT '',
            output_summary  TEXT DEFAULT '',
            error           TEXT,
            metadata        JSONB DEFAULT '{}'::jsonb,
            created_at      TIMESTAMPTZ DEFAULT now(),
            updated_at      TIMESTAMPTZ DEFAULT now()
        );

        CREATE INDEX IF NOT EXISTS idx_beads_run_id ON beads(run_id);
        CREATE INDEX IF NOT EXISTS idx_beads_status ON beads(status);
        CREATE INDEX IF NOT EXISTS idx_beads_category ON beads(category);
        CREATE INDEX IF NOT EXISTS idx_pipeline_runs_status ON pipeline_runs(status);
        "#,
    )
    .execute(pool)
    .await?;

    Ok(())
}
