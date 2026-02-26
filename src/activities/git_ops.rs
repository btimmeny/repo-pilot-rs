//! Activity: Git Operations — branching, committing, pushing, and creating merge requests.

use std::path::Path;
use std::process::Command;

/// Run a git command in the repo directory.
fn git(repo_path: &Path, args: &[&str]) -> anyhow::Result<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo_path)
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        anyhow::bail!("git {} failed: {}", args.join(" "), stderr);
    }

    Ok(stdout)
}

/// Create and checkout a new branch.
pub fn create_branch(repo_path: &Path, branch_name: &str) -> anyhow::Result<()> {
    tracing::info!(branch = branch_name, "Creating branch");
    git(repo_path, &["checkout", "-b", branch_name])?;
    Ok(())
}

/// Stage all changes and commit.
pub fn commit_changes(repo_path: &Path, message: &str) -> anyhow::Result<()> {
    tracing::info!("Committing changes");
    git(repo_path, &["add", "-A"])?;

    // Check if there's anything to commit
    let status = git(repo_path, &["status", "--porcelain"])?;
    if status.trim().is_empty() {
        tracing::info!("No changes to commit");
        return Ok(());
    }

    git(repo_path, &["commit", "-m", message])?;
    Ok(())
}

/// Push a branch to origin.
pub fn push_branch(repo_path: &Path, branch_name: &str) -> anyhow::Result<()> {
    tracing::info!(branch = branch_name, "Pushing branch");
    git(repo_path, &["push", "-u", "origin", branch_name])?;
    Ok(())
}

/// Create a pull request using the gh CLI.
pub fn create_merge_request(
    repo_path: &Path,
    branch_name: &str,
    title: &str,
    body: &str,
) -> anyhow::Result<serde_json::Value> {
    tracing::info!(branch = branch_name, "Creating pull request");

    let output = Command::new("gh")
        .args([
            "pr", "create",
            "--base", "main",
            "--head", branch_name,
            "--title", title,
            "--body", body,
        ])
        .current_dir(repo_path)
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if output.status.success() {
        Ok(serde_json::json!({
            "status": "created",
            "url": stdout.trim(),
        }))
    } else {
        Ok(serde_json::json!({
            "status": "failed",
            "error": stderr.trim(),
        }))
    }
}

/// Auto-merge if the review score meets the threshold.
pub fn auto_merge(
    repo_path: &Path,
    score: f64,
    threshold: f64,
) -> anyhow::Result<serde_json::Value> {
    if score < threshold {
        tracing::info!(score, threshold, "Score below threshold, skipping auto-merge");
        return Ok(serde_json::json!({
            "status": "skipped",
            "reason": format!("Score {:.1} < threshold {:.1}", score, threshold),
        }));
    }

    tracing::info!(score, threshold, "Auto-merging PR");

    let output = Command::new("gh")
        .args(["pr", "merge", "--merge", "--auto"])
        .current_dir(repo_path)
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if output.status.success() {
        Ok(serde_json::json!({
            "status": "merged",
            "output": stdout.trim(),
        }))
    } else {
        // Try without --auto
        let output2 = Command::new("gh")
            .args(["pr", "merge", "--merge"])
            .current_dir(repo_path)
            .output()?;

        if output2.status.success() {
            Ok(serde_json::json!({
                "status": "merged",
                "output": String::from_utf8_lossy(&output2.stdout).trim().to_string(),
            }))
        } else {
            Ok(serde_json::json!({
                "status": "merge_failed",
                "error": stderr.trim(),
            }))
        }
    }
}

/// Checkout main branch.
pub fn checkout_main(repo_path: &Path) -> anyhow::Result<()> {
    tracing::info!("Checking out main");
    git(repo_path, &["checkout", "main"])?;
    git(repo_path, &["pull", "origin", "main"])?;
    Ok(())
}

/// Push main branch.
pub fn push_main(repo_path: &Path) -> anyhow::Result<()> {
    git(repo_path, &["push", "origin", "main"])?;
    Ok(())
}
