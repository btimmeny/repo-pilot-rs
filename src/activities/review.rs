//! Activity: Review Changes — performs a code review with scoring.

use std::path::Path;

use crate::config::Config;
use crate::llm;

/// Review applied code changes and return a scored assessment.
pub async fn review_changes(
    config: &Config,
    repo_path: &Path,
    applied_changes: &[serde_json::Value],
) -> anyhow::Result<serde_json::Value> {
    tracing::info!(changes = applied_changes.len(), "Reviewing changes");

    // Build context from changed files
    let mut changes_context = String::new();
    for change in applied_changes {
        let file = change.get("file").and_then(|v| v.as_str()).unwrap_or("");
        let action = change.get("action").and_then(|v| v.as_str()).unwrap_or("");
        let imp_id = change.get("improvement_id").and_then(|v| v.as_str()).unwrap_or("");
        let diff_summary = change.get("diff_summary").and_then(|v| v.as_str()).unwrap_or("");

        let full_path = repo_path.join(file);
        let content = std::fs::read_to_string(&full_path)
            .unwrap_or_default();
        let truncated = if content.len() > 3000 {
            format!("{}...[TRUNCATED]", &content[..3000])
        } else {
            content
        };

        changes_context.push_str(&format!(
            "### {} ({})\nImprovement: {}\nSummary: {}\n```\n{}\n```\n\n",
            file, action, imp_id, diff_summary, truncated
        ));
    }

    // Hard cap
    if changes_context.len() > 40_000 {
        changes_context.truncate(40_000);
        changes_context.push_str("\n\n... [TRUNCATED — too many changes to show all]");
    }

    let raw = llm::chat(
        &config.openai_api_key,
        &config.openai_model,
        concat!(
            "You are a senior code reviewer. Review the following code changes and provide a scored assessment.\n\n",
            "Return a JSON object with:\n",
            "- \"overall_score\": float 1-10\n",
            "- \"scores\": {\"code_quality\": float, \"security\": float, \"compliance\": float, \"test_coverage\": float}\n",
            "- \"issues\": [{\"severity\": \"high\"|\"medium\"|\"low\", \"file\": str, \"description\": str}]\n",
            "- \"passed\": boolean (true if overall_score >= 7)\n",
            "- \"summary\": brief overall assessment\n\n",
            "Return ONLY valid JSON."
        ),
        &format!("Review these code changes:\n\n{}", changes_context),
        0.3,
        4096,
        true,
    )
    .await?;

    let review: serde_json::Value = serde_json::from_str(&raw)
        .unwrap_or_else(|_| serde_json::json!({
            "overall_score": 5.0,
            "scores": {},
            "issues": [],
            "passed": false,
            "summary": "Failed to parse review response",
        }));

    let score = review.get("overall_score").and_then(|v| v.as_f64()).unwrap_or(0.0);
    tracing::info!(score, "Code review complete");
    Ok(review)
}
