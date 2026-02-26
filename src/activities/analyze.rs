//! Activity: Analyze Repository — scans the target repo and generates
//! specification.md, graph.md, and architecture.md.

use std::path::Path;

use crate::config::Config;
use crate::llm;
use crate::scanner::{build_file_summary, build_tree_string, scan_repo};

/// Analysis result containing generated docs and stats.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AnalysisResult {
    pub specification: String,
    pub graph: String,
    pub architecture: String,
    pub stats: serde_json::Value,
}

/// Scan the repo and produce three documentation artifacts.
pub async fn analyze_repo(config: &Config, repo_path: &Path) -> anyhow::Result<AnalysisResult> {
    tracing::info!(repo = %repo_path.display(), "Analyzing repository");

    let scan = scan_repo(repo_path, config.max_file_size)?;
    let tree_str = build_tree_string(&scan.tree);
    let file_summary = build_file_summary(&scan.files, config.max_context_chars);

    let context = format!(
        "## Repository Structure\n```\n{}\n```\n\n## Repository Stats\n{}\n\n## File Contents\n{}",
        tree_str,
        serde_json::to_string_pretty(&scan.stats)?,
        file_summary
    );

    // Generate specification.md
    tracing::info!("Generating specification.md");
    let specification = llm::chat(
        &config.openai_api_key,
        &config.openai_model,
        concat!(
            "You are a senior technical writer. Given a repository's structure and code, ",
            "produce a comprehensive SPECIFICATION.md document. Include:\n",
            "- Project overview and purpose\n",
            "- Functional requirements (table with IDs)\n",
            "- Data models and schemas\n",
            "- API contracts (endpoints, request/response)\n",
            "- Agent behaviors and responsibilities\n",
            "- Guardrails and safety rules\n",
            "- Acceptance criteria\n",
            "Use proper markdown formatting with tables, headers, and code blocks."
        ),
        &format!("Analyze this repository and generate a complete specification document:\n\n{}", context),
        0.3,
        8192,
        false,
    )
    .await?;

    // Generate graph.md
    tracing::info!("Generating graph.md");
    let graph = llm::chat(
        &config.openai_api_key,
        &config.openai_model,
        concat!(
            "You are a software architect. Given a repository's code, produce a GRAPH.md document ",
            "that shows the system's relationships using Mermaid diagrams. Include:\n",
            "- Component dependency graph (which modules import which)\n",
            "- Data flow diagram (how data moves through the system)\n",
            "- Agent interaction sequence diagram\n",
            "- Parallel execution flow diagram\n",
            "- API request flow diagram\n",
            "Use ```mermaid code blocks for all diagrams. Add explanatory text between diagrams."
        ),
        &format!("Analyze this repository and generate comprehensive Mermaid diagrams:\n\n{}", context),
        0.3,
        8192,
        false,
    )
    .await?;

    // Generate architecture.md
    tracing::info!("Generating architecture.md");
    let architecture = llm::chat(
        &config.openai_api_key,
        &config.openai_model,
        concat!(
            "You are a principal engineer. Given a repository's code, produce an ARCHITECTURE.md ",
            "document. Include:\n",
            "- System overview and layer diagram (ASCII art)\n",
            "- Component descriptions and responsibilities\n",
            "- Data layer design\n",
            "- External dependencies and integration points\n",
            "- Security considerations\n",
            "- Scalability path\n",
            "- Error handling strategy\n",
            "Use proper markdown with tables, code blocks, and ASCII diagrams."
        ),
        &format!("Analyze this repository and generate a complete architecture document:\n\n{}", context),
        0.3,
        8192,
        false,
    )
    .await?;

    Ok(AnalysisResult {
        specification,
        graph,
        architecture,
        stats: serde_json::to_value(&scan.stats)?,
    })
}
