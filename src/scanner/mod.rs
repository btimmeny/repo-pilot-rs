//! Repo scanner — reads a target repository and builds a structured representation.

use std::collections::HashMap;
use std::path::Path;
use walkdir::WalkDir;

use crate::config::{ANALYZABLE_EXTENSIONS, SKIP_DIRS};

/// Information about a single scanned file.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileInfo {
    pub content: String,
    pub size: u64,
    pub lines: usize,
    pub ext: String,
}

/// Result of scanning a repository.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ScanResult {
    pub tree: Vec<String>,
    pub files: HashMap<String, FileInfo>,
    pub stats: ScanStats,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ScanStats {
    pub total_files: usize,
    pub analyzable_files: usize,
    pub total_lines: usize,
    pub languages: HashMap<String, usize>,
}

/// Scan a repository and return its structure + file contents.
pub fn scan_repo(repo_path: &Path, max_file_size: usize) -> anyhow::Result<ScanResult> {
    if !repo_path.is_dir() {
        anyhow::bail!("Repository path does not exist: {}", repo_path.display());
    }

    let mut tree: Vec<String> = Vec::new();
    let mut files: HashMap<String, FileInfo> = HashMap::new();
    let mut lang_counts: HashMap<String, usize> = HashMap::new();
    let mut total_lines: usize = 0;

    for entry in WalkDir::new(repo_path)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !SKIP_DIRS.iter().any(|skip| name == *skip)
        })
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        let rel = path.strip_prefix(repo_path)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();

        tree.push(rel.clone());

        let ext = path.extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_default();

        if ANALYZABLE_EXTENSIONS.contains(&ext.as_str()) {
            match std::fs::read_to_string(path) {
                Ok(mut content) => {
                    if content.len() > max_file_size {
                        content.truncate(max_file_size);
                        content.push_str("\n... [TRUNCATED]");
                    }
                    let lines = content.matches('\n').count() + 1;
                    total_lines += lines;
                    *lang_counts.entry(ext.clone()).or_insert(0) += lines;

                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    files.insert(rel, FileInfo { content, size, lines, ext });
                }
                Err(e) => {
                    tracing::warn!("Could not read {}: {}", rel, e);
                }
            }
        }
    }

    tree.sort();

    tracing::info!(
        repo = %repo_path.display(),
        total_files = tree.len(),
        analyzable = files.len(),
        total_lines,
        "Scan complete"
    );

    Ok(ScanResult {
        stats: ScanStats {
            total_files: tree.len(),
            analyzable_files: files.len(),
            total_lines,
            languages: lang_counts,
        },
        tree,
        files,
    })
}

/// Build a visual tree string from a flat file list.
pub fn build_tree_string(tree: &[String]) -> String {
    tree.iter()
        .map(|path| {
            let depth = path.matches('/').count();
            let indent = "  ".repeat(depth);
            let name = path.rsplit('/').next().unwrap_or(path);
            format!("{}├── {}", indent, name)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Build a concise summary of file contents, staying within a character budget.
/// Prioritizes .py/.rs files over docs/config.
pub fn build_file_summary(files: &HashMap<String, FileInfo>, max_chars: usize) -> String {
    // Sort: .py and .rs first, then .yml, then everything else; smallest first
    let mut sorted: Vec<(&String, &FileInfo)> = files.iter().collect();
    sorted.sort_by(|(_, a), (_, b)| {
        let pri = |ext: &str| -> u8 {
            match ext {
                ".py" | ".rs" => 0,
                ".yml" | ".yaml" => 1,
                ".sh" => 2,
                _ => 3,
            }
        };
        pri(&a.ext).cmp(&pri(&b.ext)).then(a.lines.cmp(&b.lines))
    });

    let mut parts: Vec<String> = Vec::new();
    let mut total = 0usize;

    for (rel_path, info) in &sorted {
        let lang = info.ext.trim_start_matches('.');
        let entry = format!(
            "### {} ({} lines)\n```{}\n{}\n```\n",
            rel_path, info.lines, lang, info.content
        );
        if total + entry.len() > max_chars {
            let remaining = sorted.len() - parts.len();
            parts.push(format!(
                "\n... [{} more files omitted due to context budget]\n",
                remaining
            ));
            break;
        }
        total += entry.len();
        parts.push(entry);
    }

    parts.join("\n")
}
