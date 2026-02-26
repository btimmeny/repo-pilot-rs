//! Activity: Run Tests — writes test files and executes them with pytest.

use std::path::Path;
use std::process::Command;

/// Write generated test files and run them with pytest.
pub async fn run_tests(
    repo_path: &Path,
    test_files: &[serde_json::Value],
) -> anyhow::Result<Vec<serde_json::Value>> {
    tracing::info!(files = test_files.len(), "Running tests");

    let tests_dir = repo_path.join("tests");
    std::fs::create_dir_all(&tests_dir)?;

    let mut results: Vec<serde_json::Value> = Vec::new();

    for test_file in test_files {
        let group = test_file.get("group").and_then(|v| v.as_str()).unwrap_or("unknown");
        let file_name = test_file.get("file").and_then(|v| v.as_str()).unwrap_or("");
        let test_code = test_file.get("test_code").and_then(|v| v.as_str()).unwrap_or("");
        let test_count = test_file.get("test_count").and_then(|v| v.as_i64()).unwrap_or(0);

        if file_name.is_empty() || test_code.is_empty() {
            continue;
        }

        // Write the test file
        let full_path = repo_path.join(file_name);
        if let Some(parent) = full_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&full_path, test_code)?;
        tracing::info!(file = file_name, "Wrote test file");

        // Run pytest on this specific file
        let output = Command::new("python3")
            .args(["-m", "pytest", "-v", "--tb=short", file_name])
            .current_dir(repo_path)
            .env("PYTHONPATH", repo_path.to_string_lossy().as_ref())
            .output();

        match output {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                let combined = format!("{}\n{}", stdout, stderr);
                let exit_code = out.status.code().unwrap_or(-1);

                // Parse pytest output for pass/fail counts
                let passed = count_pattern(&stdout, " passed");
                let failed = count_pattern(&stdout, " failed");

                results.push(serde_json::json!({
                    "group": group,
                    "file": file_name,
                    "test_count": test_count,
                    "passed": passed,
                    "failed": failed,
                    "exit_code": exit_code,
                    "output": &combined[..combined.len().min(2000)],
                }));

                tracing::info!(
                    group,
                    file = file_name,
                    passed,
                    failed,
                    exit_code,
                    "Test results"
                );
            }
            Err(e) => {
                results.push(serde_json::json!({
                    "group": group,
                    "file": file_name,
                    "test_count": test_count,
                    "passed": 0,
                    "failed": test_count,
                    "exit_code": -1,
                    "output": format!("Failed to run pytest: {}", e),
                }));
            }
        }
    }

    Ok(results)
}

/// Count occurrences of a pattern in pytest output (e.g., "5 passed").
fn count_pattern(output: &str, pattern: &str) -> i32 {
    for line in output.lines().rev() {
        if line.contains(pattern) {
            // Try to extract the number before the pattern
            if let Some(idx) = line.find(pattern) {
                let before = &line[..idx].trim();
                if let Some(num_str) = before.rsplit(' ').next().or(Some(before)) {
                    if let Ok(n) = num_str.parse::<i32>() {
                        return n;
                    }
                }
            }
        }
    }
    0
}
