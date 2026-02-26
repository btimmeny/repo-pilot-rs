//! Activity: Scaffold Repository — generates missing best-practice files.

use std::collections::HashMap;
use std::path::Path;

use crate::config::Config;
use crate::llm;
use crate::scanner::{build_file_summary, build_tree_string, scan_repo};

/// Checklist item for repo scaffolding.
struct ChecklistItem {
    path: &'static str,
    category: &'static str,
    description: &'static str,
}

const CHECKLIST: &[ChecklistItem] = &[
    ChecklistItem { path: "README.md", category: "docs", description: "Project overview" },
    ChecklistItem { path: "CONTRIBUTING.md", category: "docs", description: "Contribution guidelines" },
    ChecklistItem { path: "SECURITY.md", category: "docs", description: "Vulnerability reporting" },
    ChecklistItem { path: "CODE_OF_CONDUCT.md", category: "docs", description: "Community standards" },
    ChecklistItem { path: "CHANGELOG.md", category: "docs", description: "Version history" },
    ChecklistItem { path: "LICENSE", category: "legal", description: "License file" },
    ChecklistItem { path: ".env.example", category: "config", description: "Environment variables" },
    ChecklistItem { path: "Makefile", category: "tooling", description: "Common commands" },
    ChecklistItem { path: "docs/specification.md", category: "docs", description: "Functional spec" },
    ChecklistItem { path: "docs/architecture.md", category: "docs", description: "Architecture" },
    ChecklistItem { path: "docs/graph.md", category: "docs", description: "Dependency graphs" },
    ChecklistItem { path: "docs/adr/001-template.md", category: "docs", description: "ADR template" },
    ChecklistItem { path: ".github/workflows/ci.yml", category: "ci", description: "CI pipeline" },
    ChecklistItem { path: ".github/PULL_REQUEST_TEMPLATE.md", category: "ci", description: "PR template" },
    ChecklistItem { path: ".github/ISSUE_TEMPLATE/bug_report.md", category: "ci", description: "Bug report" },
    ChecklistItem { path: ".github/ISSUE_TEMPLATE/feature_request.md", category: "ci", description: "Feature request" },
];

/// Scaffold result.
#[derive(Debug, serde::Serialize)]
pub struct ScaffoldResult {
    pub stack: serde_json::Value,
    pub audit: AuditResult,
    pub created: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct AuditResult {
    pub existing: Vec<serde_json::Value>,
    pub missing: Vec<serde_json::Value>,
}

/// Detect the language/framework stack from repo contents.
fn detect_stack(tree: &[String], files: &HashMap<String, crate::scanner::FileInfo>) -> serde_json::Value {
    let mut extensions: HashMap<String, usize> = HashMap::new();
    for info in files.values() {
        *extensions.entry(info.ext.clone()).or_insert(0) += info.lines;
    }

    let has = |name: &str| tree.iter().any(|f| f.contains(name));

    let mut languages = Vec::new();
    if extensions.contains_key(".py") { languages.push("python"); }
    if extensions.contains_key(".rs") { languages.push("rust"); }
    if extensions.contains_key(".ts") || extensions.contains_key(".tsx") { languages.push("typescript"); }
    if extensions.contains_key(".js") || extensions.contains_key(".jsx") { languages.push("javascript"); }
    if extensions.contains_key(".go") { languages.push("go"); }

    let pkg_manager = if has("pyproject.toml") { "pyproject.toml" }
        else if has("requirements.txt") { "requirements.txt" }
        else if has("Cargo.toml") { "Cargo.toml" }
        else if has("package.json") { "package.json" }
        else if has("go.mod") { "go.mod" }
        else { "unknown" };

    serde_json::json!({
        "languages": languages,
        "package_manager": pkg_manager,
        "has_tests": tree.iter().any(|f| f.to_lowercase().contains("test")),
        "has_ci": has(".github/workflows") || has(".gitlab-ci"),
        "has_docker": has("Dockerfile") || has("docker-compose"),
    })
}

/// Audit the repo against the checklist.
fn audit_repo(repo_path: &Path, _tree: &[String]) -> AuditResult {
    let mut existing = Vec::new();
    let mut missing = Vec::new();

    for item in CHECKLIST {
        let full = repo_path.join(item.path);
        if full.exists() {
            existing.push(serde_json::json!({
                "path": item.path, "category": item.category, "description": item.description,
            }));
        } else {
            missing.push(serde_json::json!({
                "path": item.path, "category": item.category, "description": item.description,
            }));
        }
    }

    // Check for tests directory
    if !repo_path.join("tests").is_dir() {
        missing.push(serde_json::json!({
            "path": "tests/", "category": "testing", "description": "Test directory",
        }));
    }

    AuditResult { existing, missing }
}

/// Write a file if it doesn't already exist.
fn write_if_missing(
    repo_path: &Path,
    rel_path: &str,
    content: &str,
    created: &mut Vec<String>,
    skipped: &mut Vec<String>,
) {
    let full = repo_path.join(rel_path);
    if full.exists() {
        skipped.push(rel_path.to_string());
        return;
    }
    if let Some(parent) = full.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::write(&full, content) {
        Ok(()) => {
            created.push(rel_path.to_string());
            tracing::info!(file = rel_path, "Created");
        }
        Err(e) => {
            tracing::warn!(file = rel_path, "Failed to write: {}", e);
        }
    }
}

/// Scaffold a repository with all missing best-practice files.
pub async fn scaffold_repo(config: &Config, repo_path: &Path) -> anyhow::Result<ScaffoldResult> {
    tracing::info!(repo = %repo_path.display(), "Scaffolding repository");

    let scan = scan_repo(repo_path, config.max_file_size)?;
    let tree_str = build_tree_string(&scan.tree);
    let file_summary = build_file_summary(&scan.files, 30_000);
    let stack = detect_stack(&scan.tree, &scan.files);
    let audit = audit_repo(repo_path, &scan.tree);

    if audit.missing.is_empty() {
        tracing::info!("Repository already has all best-practice files");
        return Ok(ScaffoldResult { stack, audit, created: vec![], skipped: vec![] });
    }

    let context = format!(
        "## Repository: {}\n\n## Detected Stack\n```json\n{}\n```\n\n## File Tree\n```\n{}\n```\n\n## File Contents\n{}",
        repo_path.file_name().unwrap_or_default().to_string_lossy(),
        serde_json::to_string_pretty(&stack)?,
        tree_str,
        file_summary
    );

    let missing_paths: Vec<String> = audit.missing.iter()
        .filter_map(|m| m.get("path").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .collect();

    let mut created: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();

    let primary_lang = stack.get("languages")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or("python");

    // Generate LLM-powered files
    if missing_paths.contains(&"CONTRIBUTING.md".to_string()) {
        let content = llm::chat(
            &config.openai_api_key, &config.openai_model,
            &format!("Generate a CONTRIBUTING.md for a {} project. Include dev setup, branch naming, commit format, PR process, code style, testing.", primary_lang),
            &format!("Generate CONTRIBUTING.md:\n\n{}", context),
            0.3, 3000, false,
        ).await.unwrap_or_default();
        write_if_missing(repo_path, "CONTRIBUTING.md", &content, &mut created, &mut skipped);
    }

    if missing_paths.contains(&"Makefile".to_string()) {
        let content = llm::chat(
            &config.openai_api_key, &config.openai_model,
            &format!("Generate a Makefile for a {} project with targets: help, install, dev, test, lint, format, typecheck, clean. Use tabs. Output ONLY the Makefile content.", primary_lang),
            &format!("Generate Makefile:\n\n{}", context),
            0.3, 2000, false,
        ).await.unwrap_or_default();
        let cleaned = content.trim_start_matches("```makefile\n").trim_start_matches("```\n").trim_end_matches("```").trim();
        write_if_missing(repo_path, "Makefile", cleaned, &mut created, &mut skipped);
    }

    if missing_paths.contains(&".github/workflows/ci.yml".to_string()) {
        let content = llm::chat(
            &config.openai_api_key, &config.openai_model,
            &format!("Generate a GitHub Actions CI workflow for a {} project. Include: checkout, setup, install deps, lint, test, coverage. Output ONLY YAML.", primary_lang),
            &format!("Generate ci.yml:\n\n{}", context),
            0.3, 2000, false,
        ).await.unwrap_or_default();
        let cleaned = content.trim_start_matches("```yaml\n").trim_start_matches("```yml\n").trim_start_matches("```\n").trim_end_matches("```").trim();
        write_if_missing(repo_path, ".github/workflows/ci.yml", cleaned, &mut created, &mut skipped);
    }

    // Static template files
    if missing_paths.contains(&"SECURITY.md".to_string()) {
        write_if_missing(repo_path, "SECURITY.md", include_str!("../../templates/SECURITY.md"), &mut created, &mut skipped);
    }
    if missing_paths.contains(&"CODE_OF_CONDUCT.md".to_string()) {
        write_if_missing(repo_path, "CODE_OF_CONDUCT.md", include_str!("../../templates/CODE_OF_CONDUCT.md"), &mut created, &mut skipped);
    }
    if missing_paths.contains(&"CHANGELOG.md".to_string()) {
        write_if_missing(repo_path, "CHANGELOG.md", include_str!("../../templates/CHANGELOG.md"), &mut created, &mut skipped);
    }
    if missing_paths.contains(&".github/PULL_REQUEST_TEMPLATE.md".to_string()) {
        write_if_missing(repo_path, ".github/PULL_REQUEST_TEMPLATE.md", include_str!("../../templates/PULL_REQUEST_TEMPLATE.md"), &mut created, &mut skipped);
    }
    if missing_paths.contains(&".github/ISSUE_TEMPLATE/bug_report.md".to_string()) {
        write_if_missing(repo_path, ".github/ISSUE_TEMPLATE/bug_report.md", include_str!("../../templates/bug_report.md"), &mut created, &mut skipped);
    }
    if missing_paths.contains(&".github/ISSUE_TEMPLATE/feature_request.md".to_string()) {
        write_if_missing(repo_path, ".github/ISSUE_TEMPLATE/feature_request.md", include_str!("../../templates/feature_request.md"), &mut created, &mut skipped);
    }
    if missing_paths.contains(&"docs/adr/001-template.md".to_string()) {
        write_if_missing(repo_path, "docs/adr/001-template.md", include_str!("../../templates/adr-template.md"), &mut created, &mut skipped);
    }

    // LLM-generated docs
    if missing_paths.contains(&"docs/specification.md".to_string()) {
        let content = llm::chat(
            &config.openai_api_key, &config.openai_model,
            "Generate a comprehensive specification.md. Include: project overview, functional requirements, data models, API contracts, acceptance criteria.",
            &format!("Generate specification.md:\n\n{}", context),
            0.3, 6000, false,
        ).await.unwrap_or_default();
        write_if_missing(repo_path, "docs/specification.md", &content, &mut created, &mut skipped);
    }
    if missing_paths.contains(&"docs/architecture.md".to_string()) {
        let content = llm::chat(
            &config.openai_api_key, &config.openai_model,
            "Generate architecture.md. Include: system overview, components, data layer, deps, security, scalability.",
            &format!("Generate architecture.md:\n\n{}", context),
            0.3, 6000, false,
        ).await.unwrap_or_default();
        write_if_missing(repo_path, "docs/architecture.md", &content, &mut created, &mut skipped);
    }
    if missing_paths.contains(&"docs/graph.md".to_string()) {
        let content = llm::chat(
            &config.openai_api_key, &config.openai_model,
            "Generate graph.md with Mermaid diagrams. Include: dependency graph, data flow, sequence diagrams. Use ```mermaid blocks.",
            &format!("Generate graph.md:\n\n{}", context),
            0.3, 6000, false,
        ).await.unwrap_or_default();
        write_if_missing(repo_path, "docs/graph.md", &content, &mut created, &mut skipped);
    }

    tracing::info!(created = created.len(), skipped = skipped.len(), "Scaffolding complete");
    Ok(ScaffoldResult { stack, audit, created, skipped })
}
