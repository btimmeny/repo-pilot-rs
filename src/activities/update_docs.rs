//! Activity: Update Documentation — regenerates docs after changes.

use std::path::Path;

use crate::activities::analyze::analyze_repo;
use crate::config::Config;

/// Regenerate documentation files after code changes.
pub async fn update_docs(config: &Config, repo_path: &Path) -> anyhow::Result<Vec<String>> {
    tracing::info!("Updating documentation");

    let analysis = analyze_repo(config, repo_path).await?;

    let docs_dir = repo_path.join("docs");
    std::fs::create_dir_all(&docs_dir)?;

    let mut updated: Vec<String> = Vec::new();

    let docs = [
        ("specification.md", &analysis.specification),
        ("graph.md", &analysis.graph),
        ("architecture.md", &analysis.architecture),
    ];

    for (name, content) in &docs {
        let path = docs_dir.join(name);
        std::fs::write(&path, content)?;
        updated.push(format!("docs/{}", name));
        tracing::info!(file = %name, "Updated documentation");
    }

    Ok(updated)
}
