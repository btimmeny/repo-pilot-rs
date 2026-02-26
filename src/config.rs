//! Configuration — loads settings from environment / .env file.

use std::path::PathBuf;

/// Application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    pub openai_api_key: String,
    pub openai_model: String,
    pub database_url: String,
    pub temporal_host: String,
    pub temporal_task_queue: String,
    pub target_repo_path: PathBuf,
    pub pipeline_runs_dir: PathBuf,
    pub auto_merge_threshold: f64,
    pub improvement_branch_prefix: String,
    pub max_file_size: usize,
    pub max_context_chars: usize,
    pub server_host: String,
    pub server_port: u16,
}

/// File extensions that are analyzable.
pub const ANALYZABLE_EXTENSIONS: &[&str] = &[
    ".py", ".js", ".ts", ".jsx", ".tsx", ".md", ".yml", ".yaml",
    ".json", ".toml", ".cfg", ".ini", ".txt", ".sh", ".html", ".css",
    ".rs", ".go",
];

/// Directories to skip during scanning.
pub const SKIP_DIRS: &[&str] = &[
    ".git", ".venv", "venv", "__pycache__", "node_modules", ".mypy_cache",
    ".pytest_cache", "site", ".tox", "dist", "build", "egg-info", "target",
];

impl Config {
    /// Load configuration from environment variables with sensible defaults.
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Config {
            openai_api_key: std::env::var("OPENAI_API_KEY")
                .unwrap_or_default(),
            openai_model: std::env::var("OPENAI_MODEL")
                .unwrap_or_else(|_| "gpt-4.1".to_string()),
            database_url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgresql://repopilot:repopilot@localhost:5432/repo_pilot".to_string()),
            temporal_host: std::env::var("TEMPORAL_HOST")
                .unwrap_or_else(|_| "localhost:7233".to_string()),
            temporal_task_queue: "repo-pilot-queue".to_string(),
            target_repo_path: PathBuf::from(
                std::env::var("TARGET_REPO_PATH").unwrap_or_default(),
            ),
            pipeline_runs_dir: PathBuf::from("pipeline_runs"),
            auto_merge_threshold: std::env::var("AUTO_MERGE_THRESHOLD")
                .unwrap_or_else(|_| "7.0".to_string())
                .parse()
                .unwrap_or(7.0),
            improvement_branch_prefix: "repo-pilot".to_string(),
            max_file_size: 8_000,
            max_context_chars: 60_000,
            server_host: std::env::var("HOST")
                .unwrap_or_else(|_| "0.0.0.0".to_string()),
            server_port: std::env::var("PORT")
                .unwrap_or_else(|_| "8100".to_string())
                .parse()
                .unwrap_or(8100),
        })
    }
}
