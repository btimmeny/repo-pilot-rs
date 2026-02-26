# Repo Pilot (Rust)

Autonomous code improvement pipeline — Rust implementation.

This is a full Rust port of the [repo-pilot](https://github.com/btimmeny/repo-pilot) Python project. Same functionality, same API, compiled to a single binary.

## Features

- **Repo Analysis** — Scans any repository, generates `specification.md`, `graph.md`, `architecture.md`
- **Improvement Suggestions** — 4 categories: features, security, compliance, integration
- **Code Execution** — Applies suggested improvements to the codebase
- **Code Review** — AI-powered review with 1-10 scoring
- **Test Generation** — Creates pytest test suites for all categories
- **Test Execution** — Runs generated tests and collects results
- **Git Operations** — Branching, committing, pushing, PR creation, auto-merge
- **Documentation Updates** — Regenerates docs after changes
- **Repo Scaffolding** — Generates missing best-practice files (CONTRIBUTING, SECURITY, CI, etc.)
- **Bead Tracking** — Full audit trail with Postgres persistence
- **REST API** — Axum-based HTTP API identical to the Python version

## Tech Stack

| Component | Crate |
|-----------|-------|
| Web framework | `axum` |
| Async runtime | `tokio` |
| OpenAI | `async-openai` |
| Database | `sqlx` (Postgres) |
| Git | `git2` (libgit2) |
| File scanning | `walkdir` |
| Serialization | `serde` / `serde_json` |
| Logging | `tracing` |

## Prerequisites

- Rust 1.70+ (`rustup install stable`)
- Postgres (Docker: `docker run -d --name repo-pilot-pg -e POSTGRES_USER=repopilot -e POSTGRES_PASSWORD=repopilot -e POSTGRES_DB=repo_pilot -p 5432:5432 postgres:16-alpine`)
- OpenAI API key
- `gh` CLI (for PR creation)
- Python 3.10+ with `pytest` (for test execution on target repos)

## Setup

```bash
# Clone
git clone https://github.com/btimmeny/repo-pilot-rs.git
cd repo-pilot-rs

# Configure
cp .env.example .env
# Edit .env with your OPENAI_API_KEY and TARGET_REPO_PATH

# Build
cargo build --release

# Run
./target/release/repo-pilot-rs
# Server starts on http://0.0.0.0:8100
```

## API Endpoints

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/health` | Health check |
| `POST` | `/scaffold` | Scaffold best-practice files for a repo |
| `POST` | `/pipeline/start` | Start a code improvement pipeline run |
| `GET` | `/pipeline/runs` | List all pipeline runs |
| `GET` | `/pipeline/{run_id}` | Get pipeline run details |
| `GET` | `/beads/{run_id}` | Get all beads for a run |
| `GET` | `/beads/{run_id}/summary` | Get bead summary for a run |
| `GET` | `/bead/{bead_id}` | Get a single bead |

## Usage

```bash
# Start the server
cargo run --release

# Scaffold a repo
curl -X POST http://localhost:8100/scaffold \
  -H "Content-Type: application/json" \
  -d '{"repo_path": "/path/to/repo"}'

# Run the full pipeline
curl -X POST http://localhost:8100/pipeline/start \
  -H "Content-Type: application/json" \
  -d '{"repo_path": "/path/to/repo"}'

# Check results
curl http://localhost:8100/pipeline/runs
```

## Python vs Rust Comparison

| Metric | Python | Rust |
|--------|--------|------|
| Binary size | ~100MB (with venv) | ~25MB (single binary) |
| Startup time | ~2s | ~50ms |
| Memory usage | ~100MB | ~10MB |
| Repo scan (1000 files) | ~2s | ~50ms |
| Deployment | venv + pip + Python runtime | Single binary |

## License

MIT
