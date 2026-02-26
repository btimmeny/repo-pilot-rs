//! Postgres backing store for beads and pipeline runs.

pub mod schema;
pub mod beads;
pub mod runs;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

/// Initialize the database connection pool and create tables.
pub async fn init_pool(database_url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await?;

    schema::create_tables(&pool).await?;
    tracing::info!("Database schema initialized");
    Ok(pool)
}
