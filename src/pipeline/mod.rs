//! Pipeline orchestrator — runs the full code improvement pipeline in-process.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::Utc;
use sqlx::PgPool;

use crate::beads::BeadTracker;
use crate::config::Config;
use crate::activities::{
    analyze, suggest, execute_changes, review, test_gen, test_run, git_ops, update_docs,
};

/// Run the full pipeline in-process.
pub async fn run_pipeline(
    config: &Config,
    repo_path: &str,
    pool: Option<&PgPool>,
) -> anyhow::Result<serde_json::Value> {
    let run_id = format!(
        "run-{}-{}",
        Utc::now().format("%Y%m%d-%H%M%S"),
        &uuid::Uuid::new_v4().to_string()[..6]
    );
    let branch_name = format!("{}/{}", config.improvement_branch_prefix, run_id);
    let repo = PathBuf::from(repo_path);
    let pipeline_start = Instant::now();

    let mut tracker = BeadTracker::new(&run_id, pool.cloned());

    let mut run_record = serde_json::json!({
        "run_id": run_id,
        "target_repo": repo_path,
        "branch_name": branch_name,
        "started_at": Utc::now().to_rfc3339(),
        "status": "running",
    });

    // Persist initial run record
    if let Some(pool) = pool {
        let _ = crate::db::runs::upsert_pipeline_run(
            pool, &run_id, repo_path, &branch_name, "running",
            Some(&Utc::now().to_rfc3339()), None, None, None,
            &serde_json::json!([]), &serde_json::json!([]),
            &serde_json::json!({}), &serde_json::json!([]),
            &serde_json::json!({}), &serde_json::json!([]),
            &serde_json::json!({}), "",
        ).await;
    }

    let result = run_pipeline_steps(
        config, &repo, &run_id, &branch_name, &mut tracker, &mut run_record,
    ).await;

    if let Err(ref e) = result {
        tracing::error!("Pipeline failed: {}", e);
        run_record["status"] = serde_json::json!("failed");
        run_record["error"] = serde_json::json!(e.to_string());
    }

    // Finalize
    run_record["completed_at"] = serde_json::json!(Utc::now().to_rfc3339());
    run_record["duration_sec"] = serde_json::json!(pipeline_start.elapsed().as_secs_f64());
    run_record["beads"] = serde_json::json!(tracker.to_json_vec());
    run_record["bead_summary"] = tracker.summary();

    // Save JSON log
    let runs_dir = config.pipeline_runs_dir.clone();
    std::fs::create_dir_all(&runs_dir)?;
    let log_path = runs_dir.join(format!("{}.json", run_id));
    let log_json = serde_json::to_string_pretty(&run_record)?;
    std::fs::write(&log_path, &log_json)?;
    run_record["log_file"] = serde_json::json!(log_path.to_string_lossy());

    // Persist final run record to Postgres
    if let Some(pool) = pool {
        let _ = crate::db::runs::upsert_pipeline_run(
            pool, &run_id, repo_path, &branch_name,
            run_record["status"].as_str().unwrap_or("unknown"),
            run_record["started_at"].as_str(),
            run_record["completed_at"].as_str(),
            run_record["duration_sec"].as_f64(),
            run_record["error"].as_str(),
            run_record.get("improvements").unwrap_or(&serde_json::json!([])),
            run_record.get("code_changes").unwrap_or(&serde_json::json!([])),
            run_record.get("review").unwrap_or(&serde_json::json!({})),
            run_record.get("test_results").unwrap_or(&serde_json::json!([])),
            run_record.get("merge_result").unwrap_or(&serde_json::json!({})),
            run_record.get("docs_updated").unwrap_or(&serde_json::json!([])),
            run_record.get("repo_analysis").unwrap_or(&serde_json::json!({})),
            log_path.to_str().unwrap_or(""),
        ).await;
    }

    tracing::info!(
        run_id,
        duration_sec = pipeline_start.elapsed().as_secs_f64(),
        status = run_record["status"].as_str().unwrap_or("unknown"),
        "Pipeline complete"
    );

    Ok(run_record)
}

async fn run_pipeline_steps(
    config: &Config,
    repo: &Path,
    run_id: &str,
    branch_name: &str,
    tracker: &mut BeadTracker,
    run_record: &mut serde_json::Value,
) -> anyhow::Result<()> {
    // Step 1: Analyze
    let idx = tracker.create("Analyze Repository", "analysis", "").await;
    tracker.start(idx).await;
    let analysis = analyze::analyze_repo(config, repo).await?;
    tracker.complete(idx, &format!("{} files scanned", analysis.stats.get("total_files").and_then(|v| v.as_u64()).unwrap_or(0)), None).await;
    run_record["repo_analysis"] = serde_json::json!({"stats": analysis.stats});

    // Write initial docs
    let docs_dir = repo.join("docs");
    std::fs::create_dir_all(&docs_dir)?;
    std::fs::write(docs_dir.join("specification.md"), &analysis.specification)?;
    std::fs::write(docs_dir.join("graph.md"), &analysis.graph)?;
    std::fs::write(docs_dir.join("architecture.md"), &analysis.architecture)?;

    // Step 2: Suggest Improvements
    let idx = tracker.create("Suggest Improvements", "suggestions", "").await;
    tracker.start(idx).await;
    let improvements = suggest::suggest_improvements(config, repo).await?;
    tracker.complete(idx, &format!("{} improvements", improvements.len()), None).await;
    run_record["improvements"] = serde_json::json!(improvements);

    // Step 3: Log tasks as beads
    for imp in &improvements {
        let title = imp.get("title").and_then(|v| v.as_str()).unwrap_or("Task");
        let category = imp.get("category").and_then(|v| v.as_str()).unwrap_or("unknown");
        tracker.create(&format!("Task: {}", title), category, "").await;
    }

    // Step 4: Create branch + execute changes
    let idx = tracker.create("Create Branch", "git", "").await;
    tracker.start(idx).await;
    git_ops::create_branch(repo, branch_name)?;
    tracker.complete(idx, branch_name, None).await;

    let idx = tracker.create("Execute Code Changes", "execution", "").await;
    tracker.start(idx).await;
    let applied_changes = execute_changes::execute_changes(config, repo, &improvements).await?;
    let applied_count = applied_changes.iter()
        .filter(|c| c.get("status").and_then(|v| v.as_str()) == Some("applied"))
        .count();
    tracker.complete(idx, &format!("{} applied", applied_count), None).await;
    run_record["code_changes"] = serde_json::json!(applied_changes);

    // Commit changes
    git_ops::commit_changes(
        repo,
        &format!("repo-pilot: apply {} improvements ({})", applied_count, run_id),
    )?;

    // Step 5: Code Review
    let idx = tracker.create("Code Review", "review", "").await;
    tracker.start(idx).await;
    let review_result = review::review_changes(config, repo, &applied_changes).await?;
    let score = review_result.get("overall_score").and_then(|v| v.as_f64()).unwrap_or(0.0);
    tracker.complete(idx, &format!("Score: {:.1}/10", score), None).await;
    run_record["review"] = review_result.clone();

    // Step 6: Generate Tests
    let idx = tracker.create("Generate Tests", "testing", "").await;
    tracker.start(idx).await;
    let test_files = test_gen::generate_tests(config, repo, &improvements, &applied_changes).await?;
    let total_tests: i64 = test_files.iter()
        .filter_map(|t| t.get("test_count").and_then(|v| v.as_i64()))
        .sum();
    tracker.complete(idx, &format!("{} tests", total_tests), None).await;

    // Step 7: Execute Tests
    let idx = tracker.create("Execute Tests", "testing", "").await;
    tracker.start(idx).await;
    let test_results = test_run::run_tests(repo, &test_files).await?;
    let total_passed: i64 = test_results.iter()
        .filter_map(|r| r.get("passed").and_then(|v| v.as_i64()))
        .sum();
    let total_failed: i64 = test_results.iter()
        .filter_map(|r| r.get("failed").and_then(|v| v.as_i64()))
        .sum();
    tracker.complete(idx, &format!("{} passed, {} failed", total_passed, total_failed), None).await;
    run_record["test_results"] = serde_json::json!(test_results);

    // Commit tests
    git_ops::commit_changes(
        repo,
        &format!("repo-pilot: add test suite ({})", run_id),
    )?;

    // Step 8: Push + PR + Auto-merge
    let idx = tracker.create("Push & Merge", "git", "").await;
    tracker.start(idx).await;
    git_ops::push_branch(repo, branch_name)?;

    let pr_body = format!(
        "## Repo Pilot — Automated Improvements\n\n\
         **Run ID:** `{}`\n\
         **Improvements:** {}\n\
         **Review Score:** {:.1}/10\n\
         **Tests:** {} passed, {} failed\n",
        run_id, applied_count, score, total_passed, total_failed
    );

    let pr_result = git_ops::create_merge_request(
        repo, branch_name,
        &format!("repo-pilot: {} improvements ({})", applied_count, run_id),
        &pr_body,
    )?;

    let merge_result = git_ops::auto_merge(repo, score, config.auto_merge_threshold)?;
    let merge_status = merge_result.get("status").and_then(|v| v.as_str()).unwrap_or("unknown");
    let pr_status = pr_result.get("status").and_then(|v| v.as_str()).unwrap_or("unknown");
    tracker.complete(idx, &format!("PR: {}, Merge: {}", pr_status, merge_status), None).await;

    let mut combined_result = pr_result.clone();
    if let serde_json::Value::Object(ref m) = merge_result {
        for (k, v) in m {
            combined_result[k.clone()] = v.clone();
        }
    }
    run_record["merge_result"] = combined_result;

    if merge_status == "merged" {
        let _ = git_ops::checkout_main(repo);
    }

    // Step 9: Update docs
    let idx = tracker.create("Update Documentation", "documentation", "").await;
    tracker.start(idx).await;
    let updated_docs = update_docs::update_docs(config, repo).await?;
    tracker.complete(idx, &format!("Updated {} docs", updated_docs.len()), None).await;
    run_record["docs_updated"] = serde_json::json!(updated_docs);

    git_ops::commit_changes(
        repo,
        &format!("repo-pilot: update docs ({})", run_id),
    )?;

    if merge_status == "merged" {
        let _ = git_ops::push_main(repo);
    }

    run_record["status"] = serde_json::json!("completed");
    Ok(())
}
