use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};

use super::log_gc_artifacts::trim_build_artifacts;
use super::log_gc_fs::{dir_size, remove_tree_or_report, run_dir_timestamp};
use super::log_gc_trim::trim_run;
use crate::config::log_gc_config::LogsGcConfig;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PruneTally {
    pub removed: usize,
    pub freed: u64,
    pub trimmed: u64,
    pub aborted: bool,
}

impl PruneTally {
    pub(crate) const fn add(&mut self, other: Self) {
        self.removed = self.removed.saturating_add(other.removed);
        self.freed = self.freed.saturating_add(other.freed);
        self.trimmed = self.trimmed.saturating_add(other.trimmed);
        self.aborted |= other.aborted;
    }
}

pub(crate) fn prune_run_dirs(run_dirs: &mut Vec<PathBuf>, config: &LogsGcConfig) -> PruneTally {
    let trimmed = trim_old_runs(run_dirs, config.trim_age_days);
    let mut tally = PruneTally {
        trimmed,
        ..PruneTally::default()
    };
    while !tally.aborted && over_count_or_age(run_dirs, config) {
        remove_oldest_run(run_dirs, &mut tally);
    }
    tally
}

pub(crate) fn enforce_byte_cap(run_dirs: &mut Vec<PathBuf>, max_bytes: u64) -> PruneTally {
    let mut total_bytes = total_size(run_dirs);
    let mut tally = PruneTally::default();
    for run in run_dirs.iter().rev() {
        if total_bytes.saturating_sub(tally.freed) <= max_bytes {
            return tally;
        }
        tally.freed = tally.freed.saturating_add(trim_build_artifacts(run));
    }
    total_bytes = total_bytes.saturating_sub(tally.freed);
    while !tally.aborted && !run_dirs.is_empty() && total_bytes > max_bytes {
        total_bytes = total_bytes.saturating_sub(remove_oldest_run(run_dirs, &mut tally));
    }
    tally
}

pub(crate) fn total_size(run_dirs: &[PathBuf]) -> u64 {
    run_dirs.iter().map(|run| dir_size(run)).sum()
}

fn trim_old_runs(run_dirs: &[PathBuf], trim_age_days: Option<u64>) -> u64 {
    run_dirs
        .iter()
        .filter(|run| over_age_limit(Some(run), trim_age_days))
        .map(|run| trim_run(run))
        .sum()
}

pub(crate) fn over_count_or_age(run_dirs: &[PathBuf], config: &LogsGcConfig) -> bool {
    !run_dirs.is_empty()
        && (over_count_cap(run_dirs.len(), config.max_count)
            || over_age_limit(run_dirs.last(), config.max_age_days))
}

pub(crate) fn over_count_cap(run_count: usize, max_count: Option<u64>) -> bool {
    let Some(cap) = max_count else {
        return false;
    };
    u64::try_from(run_count).unwrap_or(u64::MAX) > cap
}

pub(crate) fn over_age_limit(oldest: Option<&PathBuf>, max_age_days: Option<u64>) -> bool {
    let Some(max_age_days) = max_age_days else {
        return false;
    };
    let Some(path) = oldest else {
        return false;
    };
    let Some(cutoff) = age_cutoff(max_age_days) else {
        return false;
    };
    run_started(path).is_some_and(|t| t < cutoff)
}

fn run_started(path: &Path) -> Option<DateTime<Utc>> {
    let name = path.file_name().and_then(|n| n.to_str())?;
    run_dir_timestamp(name).or_else(|| mtime_as_utc(path))
}

fn age_cutoff(max_age_days: u64) -> Option<DateTime<Utc>> {
    let days = Duration::try_days(i64::try_from(max_age_days).ok()?)?;
    Utc::now().checked_sub_signed(days)
}

pub(crate) fn mtime_as_utc(path: &Path) -> Option<DateTime<Utc>> {
    let modified = path.metadata().ok()?.modified().ok()?;
    Some(DateTime::<Utc>::from(modified))
}

fn remove_oldest_run(run_dirs: &mut Vec<PathBuf>, tally: &mut PruneTally) -> u64 {
    let Some(oldest) = run_dirs.last() else {
        return 0;
    };
    let size = dir_size(oldest);
    if !remove_tree_or_report(oldest) {
        tally.aborted = true;
        return 0;
    }
    run_dirs.pop();
    tally.removed += 1;
    tally.freed = tally.freed.saturating_add(size);
    size
}
