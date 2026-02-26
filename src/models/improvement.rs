//! Improvement and related models.

use serde::{Deserialize, Serialize};

/// Category of an improvement suggestion.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImprovementCategory {
    Features,
    Security,
    Compliance,
    Integration,
}

impl std::fmt::Display for ImprovementCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImprovementCategory::Features => write!(f, "features"),
            ImprovementCategory::Security => write!(f, "security"),
            ImprovementCategory::Compliance => write!(f, "compliance"),
            ImprovementCategory::Integration => write!(f, "integration"),
        }
    }
}

/// A suggested code improvement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Improvement {
    pub id: String,
    pub category: String,
    pub title: String,
    pub description: String,
    pub files_affected: Vec<String>,
    pub priority: String,
    pub changes: Vec<serde_json::Value>,
}

/// A single applied code change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppliedChange {
    pub improvement_id: String,
    pub file: String,
    pub action: String,
    pub status: String,
    pub diff_summary: String,
    pub content: Option<String>,
}
