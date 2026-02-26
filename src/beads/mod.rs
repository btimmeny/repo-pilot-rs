//! Bead Tracker — tracks discrete units of work through the pipeline.
//!
//! Every state change is persisted to Postgres in real-time.
//! Falls back to in-memory only if the DB is unavailable.

use chrono::Utc;
use sqlx::PgPool;
use std::collections::HashMap;
use std::time::Instant;

use crate::models::bead::{Bead, BeadStatus};

/// Manages a chain of beads for a single pipeline run.
pub struct BeadTracker {
    pub run_id: String,
    pub beads: Vec<Bead>,
    active: HashMap<String, Instant>,
    pool: Option<PgPool>,
}

/// Persist a bead to Postgres (best-effort). Free function to avoid borrow issues.
async fn persist(pool: &Option<PgPool>, bead: &Bead) {
    if let Some(ref pool) = pool {
        if let Err(e) = crate::db::beads::upsert_bead(pool, bead).await {
            tracing::warn!(bead_id = %bead.id, "Failed to persist bead to DB: {}", e);
        }
    }
}

impl BeadTracker {
    pub fn new(run_id: &str, pool: Option<PgPool>) -> Self {
        BeadTracker {
            run_id: run_id.to_string(),
            beads: Vec::new(),
            active: HashMap::new(),
            pool,
        }
    }

    /// Create a new bead and add it to the chain.
    pub async fn create(&mut self, name: &str, category: &str, input_summary: &str) -> usize {
        let mut bead = Bead::new(&self.run_id, name, category);
        bead.input_summary = input_summary.to_string();
        tracing::info!(bead_id = %bead.id, name, category, "[BEAD] Created");
        persist(&self.pool, &bead).await;
        self.beads.push(bead);
        self.beads.len() - 1 // return index
    }

    /// Mark a bead as running.
    pub async fn start(&mut self, idx: usize) {
        if let Some(bead) = self.beads.get_mut(idx) {
            bead.status = BeadStatus::Running;
            bead.started_at = Some(Utc::now());
            self.active.insert(bead.id.clone(), Instant::now());
            tracing::info!(bead_id = %bead.id, name = %bead.name, "[BEAD] Started");
        }
        if let Some(bead) = self.beads.get(idx) {
            persist(&self.pool, bead).await;
        }
    }

    /// Mark a bead as completed.
    pub async fn complete(&mut self, idx: usize, output_summary: &str, metadata: Option<serde_json::Value>) {
        if let Some(bead) = self.beads.get_mut(idx) {
            bead.status = BeadStatus::Completed;
            bead.completed_at = Some(Utc::now());
            bead.output_summary = output_summary.to_string();
            if let Some(meta) = metadata {
                bead.metadata = meta;
            }
            if let Some(start) = self.active.remove(&bead.id) {
                bead.duration_sec = Some(start.elapsed().as_secs_f64());
            }
            tracing::info!(
                bead_id = %bead.id,
                name = %bead.name,
                duration_sec = bead.duration_sec.unwrap_or(0.0),
                "[BEAD] Completed"
            );
        }
        if let Some(bead) = self.beads.get(idx) {
            persist(&self.pool, bead).await;
        }
    }

    /// Mark a bead as failed.
    pub async fn fail(&mut self, idx: usize, error: &str) {
        if let Some(bead) = self.beads.get_mut(idx) {
            bead.status = BeadStatus::Failed;
            bead.completed_at = Some(Utc::now());
            bead.error = Some(error.to_string());
            if let Some(start) = self.active.remove(&bead.id) {
                bead.duration_sec = Some(start.elapsed().as_secs_f64());
            }
            tracing::error!(
                bead_id = %bead.id,
                name = %bead.name,
                error,
                "[BEAD] Failed"
            );
        }
        if let Some(bead) = self.beads.get(idx) {
            persist(&self.pool, bead).await;
        }
    }

    /// Mark a bead as skipped.
    pub async fn skip(&mut self, idx: usize, reason: &str) {
        if let Some(bead) = self.beads.get_mut(idx) {
            bead.status = BeadStatus::Skipped;
            bead.output_summary = reason.to_string();
            tracing::info!(
                bead_id = %bead.id,
                name = %bead.name,
                reason,
                "[BEAD] Skipped"
            );
        }
        if let Some(bead) = self.beads.get(idx) {
            persist(&self.pool, bead).await;
        }
    }

    /// Export all beads as JSON values.
    pub fn to_json_vec(&self) -> Vec<serde_json::Value> {
        self.beads
            .iter()
            .filter_map(|b| serde_json::to_value(b).ok())
            .collect()
    }

    /// Return a summary of the bead chain.
    pub fn summary(&self) -> serde_json::Value {
        let mut statuses: HashMap<String, usize> = HashMap::new();
        for b in &self.beads {
            *statuses.entry(b.status.to_string()).or_insert(0) += 1;
        }
        let total_duration: f64 = self.beads.iter().filter_map(|b| b.duration_sec).sum();
        serde_json::json!({
            "run_id": self.run_id,
            "total_beads": self.beads.len(),
            "statuses": statuses,
            "total_duration_sec": (total_duration * 100.0).round() / 100.0,
        })
    }
}
