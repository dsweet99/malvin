use std::path::{Path, PathBuf};

use crate::config::log_gc_config::LogsGcConfig;
use crate::output::print_log_warning;
use crate::workspace::run_owner::run_is_active;
use crate::workspace::workspace_paths::read_work_dir_manifest;

use super::log_gc_fs::{list_run_dirs, remove_tree_or_report, report_undeletable};
use super::log_gc_prune::{PruneTally, prune_run_dirs};

pub(crate) fn list_log_buckets(home_logs: &Path) -> Vec<PathBuf> {
    let mut buckets = Vec::new();
    let entries = match std::fs::read_dir(home_logs) {
        Ok(e) => e,
        Err(e) => {
            print_log_warning(&format!("could not list {}: {e}", home_logs.display()));
            return buckets;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            buckets.push(path);
        }
    }
    buckets.sort();
    buckets
}

pub(crate) fn remove_bucket_if_empty(bucket: &Path, keep: Option<&Path>) {
    if keep.is_some_and(|k| k == bucket) {
        return;
    }
    let Ok(mut entries) = std::fs::read_dir(bucket) else {
        return;
    };
    if entries.next().is_some() {
        return;
    }
    if let Err(e) = std::fs::remove_dir(bucket) {
        report_undeletable(bucket, &e);
    }
}

fn is_under_system_temp(path: &Path) -> bool {
    let temp = std::env::temp_dir();
    path.starts_with(&temp) || temp.canonicalize().is_ok_and(|real| path.starts_with(real))
}

fn work_dir_was_temporary_and_is_gone(work: &Path) -> bool {
    is_under_system_temp(work) && matches!(work.try_exists(), Ok(false))
}

pub(crate) fn bucket_is_ephemeral_orphan(runs: &[PathBuf]) -> bool {
    if runs.is_empty() || runs.iter().any(|run| run_is_active(run)) {
        return false;
    }
    runs.iter().all(|run| {
        read_work_dir_manifest(run).is_some_and(|work| work_dir_was_temporary_and_is_gone(&work))
    })
}

fn remove_orphan_bucket(bucket: &Path, runs: &[PathBuf]) -> PruneTally {
    let freed = super::log_gc_fs::dir_size(bucket);
    if remove_tree_or_report(bucket) {
        PruneTally {
            removed: runs.len(),
            freed,
            ..PruneTally::default()
        }
    } else {
        PruneTally {
            aborted: true,
            ..PruneTally::default()
        }
    }
}

pub(crate) fn prune_all_log_buckets(
    home_logs: &Path,
    config: &LogsGcConfig,
    protect_run: Option<&Path>,
    keep_bucket: Option<&Path>,
) -> PruneTally {
    let mut total = PruneTally::default();
    for bucket in list_log_buckets(home_logs) {
        let mut runs = list_run_dirs(&bucket);
        let keep = keep_bucket.is_some_and(|k| k == bucket.as_path());
        let tally = if !keep && bucket_is_ephemeral_orphan(&runs) {
            remove_orphan_bucket(&bucket, &runs)
        } else {
            runs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
            prune_run_dirs(&mut runs, config, protect_run)
        };
        total.removed = total.removed.saturating_add(tally.removed);
        total.freed = total.freed.saturating_add(tally.freed);
        total.trimmed = total.trimmed.saturating_add(tally.trimmed);
        total.aborted |= tally.aborted;
        if !tally.aborted {
            remove_bucket_if_empty(&bucket, keep_bucket);
        }
    }
    total
}
