//! Bead — a single tracked unit of work in the pipeline.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Status of a bead in the pipeline.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BeadStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Skipped,
}

impl std::fmt::Display for BeadStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BeadStatus::Pending => write!(f, "pending"),
            BeadStatus::Running => write!(f, "running"),
            BeadStatus::Completed => write!(f, "completed"),
            BeadStatus::Failed => write!(f, "failed"),
            BeadStatus::Skipped => write!(f, "skipped"),
        }
    }
}

impl From<String> for BeadStatus {
    fn from(s: String) -> Self {
        match s.as_str() {
            "running" => BeadStatus::Running,
            "completed" => BeadStatus::Completed,
            "failed" => BeadStatus::Failed,
            "skipped" => BeadStatus::Skipped,
            _ => BeadStatus::Pending,
        }
    }
}

/// A single tracked unit of work in the pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bead {
    pub id: String,
    pub run_id: String,
    pub name: String,
    pub category: String,
    pub status: BeadStatus,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub duration_sec: Option<f64>,
    pub input_summary: String,
    pub output_summary: String,
    pub error: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Row returned from the beads table.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct BeadRow {
    pub id: String,
    pub run_id: String,
    pub name: String,
    pub category: String,
    pub status: String,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub duration_sec: Option<f64>,
    pub input_summary: String,
    pub output_summary: String,
    pub error: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Aggregate summary of beads for a run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeadSummary {
    pub total_beads: i64,
    pub completed: i64,
    pub failed: i64,
    pub running: i64,
    pub pending: i64,
    pub skipped: i64,
    pub total_duration_sec: f64,
}

impl Bead {
    pub fn new(run_id: &str, name: &str, category: &str) -> Self {
        Bead {
            id: format!("bead-{}", &uuid::Uuid::new_v4().to_string()[..8]),
            run_id: run_id.to_string(),
            name: name.to_string(),
            category: category.to_string(),
            status: BeadStatus::Pending,
            started_at: None,
            completed_at: None,
            duration_sec: None,
            input_summary: String::new(),
            output_summary: String::new(),
            error: None,
            metadata: serde_json::json!({}),
            created_at: Some(Utc::now()),
            updated_at: Some(Utc::now()),
        }
    }
}
