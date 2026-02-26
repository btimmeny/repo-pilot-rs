//! Test case and test result models.

use serde::{Deserialize, Serialize};

/// Group for tests (matches improvement categories).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TestGroup {
    Features,
    Security,
    Compliance,
    Integration,
}

/// A single test case.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCase {
    pub id: String,
    pub group: String,
    pub name: String,
    pub description: String,
    pub test_code: String,
    pub file_path: String,
}

/// Result of running a test file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestFileResult {
    pub group: String,
    pub file: String,
    pub test_count: i32,
    pub passed: i32,
    pub failed: i32,
    pub errors: Vec<String>,
    pub output: String,
    pub exit_code: i32,
}
