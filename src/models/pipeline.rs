//! Pipeline run models.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Complete record of a pipeline execution.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PipelineRun {
    pub run_id: String,
    pub target_repo: String,
    pub branch_name: String,
    pub status: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub duration_sec: Option<f64>,
    pub error: Option<String>,
    pub improvements: Vec<serde_json::Value>,
    pub code_changes: Vec<serde_json::Value>,
    pub review: serde_json::Value,
    pub test_results: Vec<serde_json::Value>,
    pub merge_result: serde_json::Value,
    pub docs_updated: Vec<String>,
    pub repo_analysis: serde_json::Value,
    pub beads: Vec<serde_json::Value>,
    pub bead_summary: serde_json::Value,
    pub log_file: String,
}

/// Row returned from the pipeline_runs table.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct PipelineRunRow {
    pub run_id: String,
    pub target_repo: String,
    pub branch_name: Option<String>,
    pub status: String,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub duration_sec: Option<f64>,
    pub error: Option<String>,
    pub improvements: serde_json::Value,
    pub code_changes: serde_json::Value,
    pub review: serde_json::Value,
    pub test_results: serde_json::Value,
    pub merge_result: serde_json::Value,
    pub docs_updated: serde_json::Value,
    pub repo_analysis: serde_json::Value,
    pub log_file: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}
