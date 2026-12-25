use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

use crate::output::{MALVIN_WHO, print_stdout_line};
use crate::workspace::workspace_paths::{malvin_home_logs_root, malvin_logs_root};

pub use crate::config::log_gc_config::load_logs_gc_config;

#[path = "log_gc_artifacts.rs"]
mod log_gc_artifacts;
#[path = "log_gc_buckets.rs"]
mod log_gc_buckets;
#[path = "log_gc_fs.rs"]
mod log_gc_fs;
#[path = "log_gc_prune.rs"]
mod log_gc_prune;
#[path = "log_gc_trim.rs"]
mod log_gc_trim;

#[cfg(test)]
pub(crate) use log_gc_fs::{
    dir_size, dir_size_inner, is_run_log_dir_name, list_run_dirs, remove_tree, run_dir_timestamp,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PruneResult {
    pub removed: usize,
    pub freed: u64,
    pub trimmed: u64,
}

fn prune_logs(work_dir: &Path, protect_run: Option<&Path>) -> PruneResult {
    let config = load_logs_gc_config();
    let home_logs = malvin_home_logs_root();
    if !home_logs.is_dir() {
        return PruneResult::default();
    }
    let keep_bucket = malvin_logs_root(work_dir);
    let tally = log_gc_buckets::prune_all_log_buckets(
        &home_logs,
        &config,
        protect_run,
        Some(keep_bucket.as_path()),
    );
    PruneResult {
        removed: tally.removed,
        freed: tally.freed,
        trimmed: tally.trimmed,
    }
}

pub(crate) fn prune_result_message(result: PruneResult) -> Option<String> {
    let freed = crate::byte_size::format_bytes(result.freed);
    if result.removed > 0 {
        Some(format!(
            "Pruned {} run log(s) (~{freed} freed)",
            result.removed
        ))
    } else if result.freed > 0 {
        Some(format!(
            "Removed rebuildable build output from older run logs (~{freed} freed)"
        ))
    } else {
        None
    }
}

pub(crate) fn trim_result_message(result: PruneResult) -> Option<String> {
    (result.trimmed > 0).then(|| {
        format!(
            "Trimmed large and binary files from old run logs (~{} freed)",
            crate::byte_size::format_bytes(result.trimmed)
        )
    })
}

fn emit_prune_result(result: PruneResult) {
    if let Some(message) = trim_result_message(result) {
        print_stdout_line(MALVIN_WHO, &message);
    }
    if let Some(message) = prune_result_message(result) {
        print_stdout_line(MALVIN_WHO, &message);
    }
}

pub fn prune_logs_after_run_created(work_dir: &Path, protect_run: &Path) {
    emit_prune_result(prune_logs(work_dir, Some(protect_run)));
}

#[derive(Debug)]
pub struct BackgroundPrune(Option<std::thread::JoinHandle<PruneResult>>);

impl BackgroundPrune {
    pub(crate) fn start(work_dir: &Path, protect_run: &Path) -> Self {
        let work = work_dir.to_path_buf();
        let protect = protect_run.to_path_buf();
        let spawned = std::thread::Builder::new()
            .name("log-prune".to_string())
            .spawn(move || prune_logs(&work, Some(&protect)));
        if spawned.is_err() {
            prune_logs_after_run_created(work_dir, protect_run);
        }
        Self(spawned.ok())
    }
}

impl Drop for BackgroundPrune {
    fn drop(&mut self) {
        if let Some(Ok(result)) = self.0.take().map(std::thread::JoinHandle::join) {
            emit_prune_result(result);
        }
    }
}

#[cfg(test)]
#[path = "log_gc_tests.rs"]
mod log_gc_tests;

#[cfg(test)]
#[path = "log_gc_v1_tests.rs"]
mod log_gc_v1_tests;

#[cfg(test)]
#[path = "log_gc_cross_tests.rs"]
mod log_gc_cross_tests;

#[cfg(test)]
#[path = "log_gc_active_tests.rs"]
mod log_gc_active_tests;

#[cfg(test)]
#[path = "log_gc_total_tests.rs"]
mod log_gc_total_tests;
