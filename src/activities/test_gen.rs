//! Activity: Generate Tests — creates test cases for the modified codebase.

use std::path::Path;

use crate::config::Config;
use crate::llm;
use crate::scanner::{build_file_summary, scan_repo};

/// Generate test files for the applied improvements.
pub async fn generate_tests(
    config: &Config,
    repo_path: &Path,
    improvements: &[serde_json::Value],
    applied_changes: &[serde_json::Value],
) -> anyhow::Result<Vec<serde_json::Value>> {
    tracing::info!("Generating tests");

    let scan = scan_repo(repo_path, config.max_file_size)?;
    let file_summary = build_file_summary(&scan.files, 30_000);

    let groups = ["features", "security", "compliance", "integration"];
    let mut test_files: Vec<serde_json::Value> = Vec::new();

    for group in &groups {
        let group_improvements: Vec<&serde_json::Value> = improvements
            .iter()
            .filter(|imp| {
                imp.get("category")
                    .and_then(|v| v.as_str())
                    .map(|c| c == *group)
                    .unwrap_or(false)
            })
            .collect();

        let group_changes: Vec<&serde_json::Value> = applied_changes
            .iter()
            .filter(|c| {
                let imp_id = c.get("improvement_id").and_then(|v| v.as_str()).unwrap_or("");
                group_improvements.iter().any(|imp| {
                    imp.get("id").and_then(|v| v.as_str()).unwrap_or("") == imp_id
                })
            })
            .collect();

        if group_improvements.is_empty() {
            continue;
        }

        let improvements_json = serde_json::to_string_pretty(&group_improvements)?;
        let changes_json = serde_json::to_string_pretty(&group_changes)?;

        let raw = llm::chat(
            &config.openai_api_key,
            &config.openai_model,
            &format!(
                concat!(
                    "You are a senior test engineer. Generate pytest test code for the '{}' category.\n\n",
                    "Return a JSON object with:\n",
                    "- \"test_code\": complete Python pytest file content\n",
                    "- \"test_count\": number of test functions\n\n",
                    "Use mocks where needed (especially for OpenAI calls). Include proper imports.\n",
                    "Return ONLY valid JSON."
                ),
                group
            ),
            &format!(
                "Improvements:\n{}\n\nApplied changes:\n{}\n\nRepository context:\n{}",
                improvements_json, changes_json, file_summary
            ),
            0.3,
            4096,
            true,
        )
        .await;

        match raw {
            Ok(response) => {
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&response) {
                    let test_code = parsed.get("test_code").and_then(|v| v.as_str()).unwrap_or("");
                    let test_count = parsed.get("test_count").and_then(|v| v.as_i64()).unwrap_or(0);

                    let file_name = format!("tests/test_{}.py", group);
                    test_files.push(serde_json::json!({
                        "group": group,
                        "file": file_name,
                        "test_code": test_code,
                        "test_count": test_count,
                    }));
                }
            }
            Err(e) => {
                tracing::warn!(group, "Failed to generate tests: {}", e);
            }
        }
    }

    let total_tests: i64 = test_files
        .iter()
        .filter_map(|t| t.get("test_count").and_then(|v| v.as_i64()))
        .sum();

    tracing::info!(files = test_files.len(), total_tests, "Tests generated");
    Ok(test_files)
}
