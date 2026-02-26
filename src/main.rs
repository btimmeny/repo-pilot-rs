//! Repo Pilot (Rust) — Autonomous code improvement pipeline.
//!
//! REST API for analyzing repositories, suggesting improvements,
//! executing changes, reviewing code, generating tests, and creating PRs.

mod api;
mod beads;
mod config;
mod db;
mod llm;
mod models;
mod pipeline;
mod scanner;
mod activities;

use std::sync::Arc;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env file
    let _ = dotenvy::dotenv();

    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(true)
        .init();

    // Load configuration
    let config = config::Config::from_env()?;
    tracing::info!(
        host = %config.server_host,
        port = config.server_port,
        model = %config.openai_model,
        "Starting Repo Pilot (Rust)"
    );

    // Connect to Postgres (optional — graceful degradation)
    let pool = match db::init_pool(&config.database_url).await {
        Ok(pool) => {
            tracing::info!("Connected to Postgres");
            Some(pool)
        }
        Err(e) => {
            tracing::warn!("Could not connect to Postgres: {} (beads will be in-memory only)", e);
            None
        }
    };

    // Build the API
    let state = api::AppState {
        config: Arc::new(config.clone()),
        pool,
    };
    let app = api::build_router(state);

    // Start the server
    let addr = format!("{}:{}", config.server_host, config.server_port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(addr = %addr, "Server listening");

    axum::serve(listener, app).await?;

    Ok(())
}
