//! Activity: Suggest Improvements — proposes code improvements in 4 categories.

use std::path::Path;

use crate::config::Config;
use crate::llm;
use crate::scanner::{build_file_summary, build_tree_string, scan_repo};

/// Suggest improvements for the repository.
pub async fn suggest_improvements(
    config: &Config,
    repo_path: &Path,
) -> anyhow::Result<Vec<serde_json::Value>> {
    tracing::info!(repo = %repo_path.display(), "Suggesting improvements");

    let scan = scan_repo(repo_path, config.max_file_size)?;
    let tree_str = build_tree_string(&scan.tree);
    let file_summary = build_file_summary(&scan.files, config.max_context_chars);

    let context = format!(
        "## Repository Structure\n```\n{}\n```\n\n## File Contents\n{}",
        tree_str, file_summary
    );

    let raw = llm::chat(
        &config.openai_api_key,
        &config.openai_model,
        concat!(
            "You are a senior software engineer. Analyze the repository and suggest concrete improvements.\n\n",
            "Return a JSON object with key \"improvements\" containing an array of improvement objects.\n",
            "Each improvement must have:\n",
            "- \"id\": unique ID like \"IMP-001\"\n",
            "- \"category\": one of \"features\", \"security\", \"compliance\", \"integration\"\n",
            "- \"title\": short descriptive title\n",
            "- \"description\": detailed description of the change\n",
            "- \"files_affected\": array of file paths that would be changed\n",
            "- \"priority\": \"low\", \"medium\", or \"high\"\n\n",
            "Suggest 4 improvements per category (16 total). Be specific about code changes.\n",
            "Return ONLY valid JSON."
        ),
        &format!("Analyze and suggest improvements:\n\n{}", context),
        0.3,
        8192,
        true,
    )
    .await?;

    let parsed: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| anyhow::anyhow!("Failed to parse improvements JSON: {}", e))?;

    let improvements = parsed
        .get("improvements")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    tracing::info!(count = improvements.len(), "Improvements suggested");
    Ok(improvements)
}
