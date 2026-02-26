//! Activity: Execute Changes — generates and applies code modifications.

use std::path::Path;

use crate::config::Config;
use crate::llm;
use crate::scanner::{build_file_summary, scan_repo};

/// Execute code changes based on suggested improvements.
pub async fn execute_changes(
    config: &Config,
    repo_path: &Path,
    improvements: &[serde_json::Value],
) -> anyhow::Result<Vec<serde_json::Value>> {
    tracing::info!(count = improvements.len(), "Executing code changes");

    let scan = scan_repo(repo_path, config.max_file_size)?;
    let file_summary = build_file_summary(&scan.files, 30_000);

    let mut applied_changes: Vec<serde_json::Value> = Vec::new();

    for imp in improvements {
        let imp_id = imp.get("id").and_then(|v| v.as_str()).unwrap_or("unknown");
        let title = imp.get("title").and_then(|v| v.as_str()).unwrap_or("untitled");
        let description = imp.get("description").and_then(|v| v.as_str()).unwrap_or("");
        let files_affected: Vec<&str> = imp
            .get("files_affected")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();

        tracing::info!(improvement = imp_id, title, "Generating changes");

        // Build context for the specific files
        let mut file_contexts = String::new();
        for file_path in &files_affected {
            let full_path = repo_path.join(file_path);
            if full_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&full_path) {
                    let truncated = if content.len() > 4000 {
                        format!("{}... [TRUNCATED]", &content[..4000])
                    } else {
                        content
                    };
                    file_contexts.push_str(&format!("### {}\n```\n{}\n```\n\n", file_path, truncated));
                }
            }
        }

        let prompt = format!(
            "Improvement: {} — {}\nDescription: {}\n\nExisting files:\n{}\n\nRepository context:\n{}",
            imp_id, title, description, file_contexts, file_summary
        );

        let raw = llm::chat(
            &config.openai_api_key,
            &config.openai_model,
            concat!(
                "You are a senior developer. Given an improvement description and the current code, ",
                "generate the COMPLETE updated file contents.\n\n",
                "Return a JSON object with key \"changes\" containing an array of objects, each with:\n",
                "- \"file\": relative file path\n",
                "- \"action\": \"modify\" or \"create\"\n",
                "- \"content\": the COMPLETE new file content\n",
                "- \"diff_summary\": brief description of what changed\n\n",
                "Return ONLY valid JSON. Generate complete, working code."
            ),
            &prompt,
            0.3,
            8192,
            true,
        )
        .await;

        match raw {
            Ok(response) => {
                match serde_json::from_str::<serde_json::Value>(&response) {
                    Ok(parsed) => {
                        let changes = parsed
                            .get("changes")
                            .and_then(|v| v.as_array())
                            .cloned()
                            .unwrap_or_default();

                        for change in &changes {
                            let file = change.get("file").and_then(|v| v.as_str()).unwrap_or("");
                            let content = change.get("content").and_then(|v| v.as_str()).unwrap_or("");
                            let action = change.get("action").and_then(|v| v.as_str()).unwrap_or("modify");
                            let diff_summary = change.get("diff_summary").and_then(|v| v.as_str()).unwrap_or("");

                            if !file.is_empty() && !content.is_empty() {
                                let full_path = repo_path.join(file);
                                if let Some(parent) = full_path.parent() {
                                    let _ = std::fs::create_dir_all(parent);
                                }
                                match std::fs::write(&full_path, content) {
                                    Ok(()) => {
                                        applied_changes.push(serde_json::json!({
                                            "improvement_id": imp_id,
                                            "file": file,
                                            "action": action,
                                            "status": "applied",
                                            "diff_summary": diff_summary,
                                        }));
                                        tracing::info!(file, action, "Applied change");
                                    }
                                    Err(e) => {
                                        applied_changes.push(serde_json::json!({
                                            "improvement_id": imp_id,
                                            "file": file,
                                            "action": action,
                                            "status": "failed",
                                            "error": e.to_string(),
                                        }));
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!(improvement = imp_id, "Failed to parse changes: {}", e);
                        applied_changes.push(serde_json::json!({
                            "improvement_id": imp_id,
                            "status": "failed",
                            "error": format!("JSON parse error: {}", e),
                        }));
                    }
                }
            }
            Err(e) => {
                tracing::warn!(improvement = imp_id, "LLM call failed: {}", e);
                applied_changes.push(serde_json::json!({
                    "improvement_id": imp_id,
                    "status": "failed",
                    "error": e.to_string(),
                }));
            }
        }
    }

    let applied_count = applied_changes
        .iter()
        .filter(|c| c.get("status").and_then(|v| v.as_str()) == Some("applied"))
        .count();

    tracing::info!(applied = applied_count, total = applied_changes.len(), "Changes executed");
    Ok(applied_changes)
}
