//! Code review result models.

use serde::{Deserialize, Serialize};

/// Code review result with scoring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewResult {
    pub overall_score: f64,
    pub scores: serde_json::Value,
    pub issues: Vec<serde_json::Value>,
    pub passed: bool,
    pub summary: String,
}
