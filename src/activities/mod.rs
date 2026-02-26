//! Pipeline activities — each module implements one step of the pipeline.

pub mod analyze;
pub mod suggest;
pub mod execute_changes;
pub mod review;
pub mod test_gen;
pub mod test_run;
pub mod git_ops;
pub mod update_docs;
pub mod scaffold;
