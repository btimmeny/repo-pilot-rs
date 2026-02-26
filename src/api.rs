//! Axum REST API — routes for Repo Pilot.

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use sqlx::PgPool;

use crate::config::Config;
use crate::db;

/// Shared application state.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub pool: Option<PgPool>,
}

/// Build the axum router with all routes.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/scaffold", post(scaffold))
        .route("/pipeline/start", post(start_pipeline))
        .route("/pipeline/runs", get(list_pipeline_runs))
        .route("/pipeline/{run_id}", get(get_pipeline_run))
        .route("/beads/{run_id}", get(get_beads))
        .route("/beads/{run_id}/summary", get(get_bead_summary))
        .route("/bead/{bead_id}", get(get_single_bead))
        .with_state(state)
}

// ── Health ────────────────────────────────────────────────────────────

async fn health(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "repo-pilot-rs",
        "database_connected": state.pool.is_some(),
    }))
}

// ── Scaffold ─────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct ScaffoldRequest {
    repo_path: String,
    #[serde(default = "default_true")]
    commit: bool,
}

fn default_true() -> bool { true }

async fn scaffold(
    State(state): State<AppState>,
    Json(req): Json<ScaffoldRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let repo_path = std::path::Path::new(&req.repo_path);
    if !repo_path.is_dir() {
        return Err((StatusCode::BAD_REQUEST, format!("Repository not found: {}", req.repo_path)));
    }

    let result = crate::activities::scaffold::scaffold_repo(&state.config, repo_path)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut response = serde_json::to_value(&result)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if req.commit && !result.created.is_empty() {
        match crate::activities::git_ops::commit_changes(
            repo_path,
            &format!("repo-pilot: scaffold {} best-practice files", result.created.len()),
        ) {
            Ok(()) => { response["committed"] = serde_json::json!(true); }
            Err(e) => {
                response["committed"] = serde_json::json!(false);
                response["commit_error"] = serde_json::json!(e.to_string());
            }
        }
    }

    Ok(Json(response))
}

// ── Pipeline ──────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct PipelineStartRequest {
    repo_path: Option<String>,
}

async fn start_pipeline(
    State(state): State<AppState>,
    Json(req): Json<PipelineStartRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let repo_path = req.repo_path
        .unwrap_or_else(|| state.config.target_repo_path.to_string_lossy().to_string());

    let path = std::path::Path::new(&repo_path);
    if !path.is_dir() {
        return Err((StatusCode::BAD_REQUEST, format!("Repository not found: {}", repo_path)));
    }

    let config = state.config.clone();
    let pool = state.pool.clone();

    // Run pipeline in a spawned task so we don't block the response
    let run_result = crate::pipeline::run_pipeline(&config, &repo_path, pool.as_ref()).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let run_id = run_result.get("run_id").and_then(|v| v.as_str()).unwrap_or("unknown");
    let status = run_result.get("status").and_then(|v| v.as_str()).unwrap_or("unknown");

    Ok(Json(serde_json::json!({
        "run_id": run_id,
        "status": status,
        "message": format!("Pipeline completed. Run ID: {}", run_id),
    })))
}

// ── Pipeline Queries ──────────────────────────────────────────────────

#[derive(Deserialize)]
struct ListQuery {
    status: Option<String>,
    limit: Option<i64>,
}

async fn list_pipeline_runs(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let limit = query.limit.unwrap_or(50);

    if let Some(ref pool) = state.pool {
        let runs = db::runs::list_pipeline_runs(pool, limit, query.status.as_deref())
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        return Ok(Json(serde_json::json!({"runs": runs})));
    }

    // Fallback: read from JSON files
    let runs_dir = &state.config.pipeline_runs_dir;
    let mut runs = Vec::new();
    if runs_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(runs_dir) {
            for entry in entries.flatten() {
                if entry.path().extension().map(|e| e == "json").unwrap_or(false) {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        if let Ok(data) = serde_json::from_str::<serde_json::Value>(&content) {
                            runs.push(serde_json::json!({
                                "run_id": data.get("run_id"),
                                "status": data.get("status"),
                                "started_at": data.get("started_at"),
                                "duration_sec": data.get("duration_sec"),
                            }));
                        }
                    }
                }
            }
        }
    }
    Ok(Json(serde_json::json!({"runs": runs})))
}

async fn get_pipeline_run(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    // Check Postgres first
    if let Some(ref pool) = state.pool {
        if let Ok(Some(row)) = db::runs::get_pipeline_run(pool, &run_id).await {
            let beads = db::beads::get_beads_for_run(pool, &run_id).await.unwrap_or_default();
            let summary = db::beads::get_bead_summary(pool, &run_id).await.unwrap_or(
                crate::models::bead::BeadSummary {
                    total_beads: 0, completed: 0, failed: 0, running: 0, pending: 0, skipped: 0, total_duration_sec: 0.0
                }
            );
            let mut result = serde_json::to_value(&row)
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            result["beads"] = serde_json::to_value(&beads).unwrap_or_default();
            result["bead_summary"] = serde_json::to_value(&summary).unwrap_or_default();
            return Ok(Json(result));
        }
    }

    // Fallback: JSON file
    let log_file = state.config.pipeline_runs_dir.join(format!("{}.json", run_id));
    if log_file.exists() {
        let content = std::fs::read_to_string(&log_file)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let data: serde_json::Value = serde_json::from_str(&content)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        return Ok(Json(data));
    }

    Err((StatusCode::NOT_FOUND, format!("Run not found: {}", run_id)))
}

// ── Bead Queries ──────────────────────────────────────────────────────

#[derive(Deserialize)]
struct BeadQuery {
    status: Option<String>,
    category: Option<String>,
}

async fn get_beads(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    Query(query): Query<BeadQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let pool = state.pool.as_ref()
        .ok_or((StatusCode::SERVICE_UNAVAILABLE, "Database not connected".to_string()))?;

    let beads = if let Some(ref status) = query.status {
        db::beads::get_beads_by_status(pool, status, Some(&run_id)).await
    } else if let Some(ref category) = query.category {
        db::beads::get_beads_by_category(pool, category, Some(&run_id)).await
    } else {
        db::beads::get_beads_for_run(pool, &run_id).await
    }
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::json!({
        "run_id": run_id,
        "beads": beads,
        "count": beads.len(),
    })))
}

async fn get_bead_summary(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let pool = state.pool.as_ref()
        .ok_or((StatusCode::SERVICE_UNAVAILABLE, "Database not connected".to_string()))?;

    let summary = db::beads::get_bead_summary(pool, &run_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::json!({
        "run_id": run_id,
        "total_beads": summary.total_beads,
        "completed": summary.completed,
        "failed": summary.failed,
        "running": summary.running,
        "pending": summary.pending,
        "skipped": summary.skipped,
        "total_duration_sec": summary.total_duration_sec,
    })))
}

async fn get_single_bead(
    State(state): State<AppState>,
    Path(bead_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let pool = state.pool.as_ref()
        .ok_or((StatusCode::SERVICE_UNAVAILABLE, "Database not connected".to_string()))?;

    let bead = db::beads::get_bead(pool, &bead_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match bead {
        Some(b) => Ok(Json(serde_json::to_value(&b).unwrap_or_default())),
        None => Err((StatusCode::NOT_FOUND, format!("Bead not found: {}", bead_id))),
    }
}
