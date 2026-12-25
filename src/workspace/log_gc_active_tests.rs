use super::log_gc_buckets::prune_all_log_buckets;
use super::log_gc_prune::PruneTally;
use crate::config::log_gc_config::LogsGcConfig;
use crate::workspace::run_id::{RunDirOptions, create_run_dir};
use crate::workspace::run_owner::{record_exited_owner, record_run_owner, run_is_active};
use crate::workspace::workspace_paths::write_work_dir_manifest;
use std::path::{Path, PathBuf};

const FINISHED_RUN: &str = "20200101_000000_finished";
const ACTIVE_RUN: &str = "20200102_000000_active01";
const NO_LIMITS: LogsGcConfig = LogsGcConfig {
    max_count: None,
    max_age_days: None,
    max_bytes: None,
    trim_age_days: None,
};

fn seed_run(logs: &Path, name: &str) -> PathBuf {
    let run = logs.join("otherproject").join(name);
    std::fs::create_dir_all(run.join("_run")).expect("mkdir run");
    std::fs::write(run.join("_run/output"), vec![0u8; 4096]).expect("write output");
    run
}

#[test]
fn another_projects_active_run_survives_every_limit() {
    let limits = [
        LogsGcConfig {
            max_bytes: Some(1),
            ..NO_LIMITS
        },
        LogsGcConfig {
            max_count: Some(0),
            ..NO_LIMITS
        },
        LogsGcConfig {
            max_age_days: Some(1),
            ..NO_LIMITS
        },
    ];
    for config in limits {
        let tmp = tempfile::tempdir().expect("tempdir");
        let finished = seed_run(tmp.path(), FINISHED_RUN);
        record_exited_owner(&finished);
        let active = seed_run(tmp.path(), ACTIVE_RUN);
        record_run_owner(&active).expect("owner");

        let removed = prune_all_log_buckets(tmp.path(), &config, None, None).removed;

        assert!(active.join("_run/output").is_file(), "{config:?}");
        assert!(!finished.exists(), "{config:?}");
        assert_eq!(removed, 1, "{config:?}");
    }
}

#[test]
fn a_large_active_run_does_not_cause_finished_runs_to_be_deleted() {
    let limits = [
        LogsGcConfig {
            max_bytes: Some(5000),
            ..NO_LIMITS
        },
        LogsGcConfig {
            max_count: Some(1),
            ..NO_LIMITS
        },
    ];
    for config in limits {
        let tmp = tempfile::tempdir().expect("tempdir");
        let finished = seed_run(tmp.path(), FINISHED_RUN);
        record_exited_owner(&finished);
        let active = seed_run(tmp.path(), ACTIVE_RUN);
        record_run_owner(&active).expect("owner");
        std::fs::write(active.join("_run/large"), vec![0u8; 50_000]).expect("write large");

        let pruned = prune_all_log_buckets(tmp.path(), &config, None, None);

        assert_eq!(pruned, PruneTally::default(), "{config:?}");
        assert!(finished.join("_run/output").is_file(), "{config:?}");
        assert!(active.join("_run/large").is_file(), "{config:?}");
    }
}

#[test]
fn an_over_age_active_run_does_not_cause_newer_runs_to_be_deleted() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let active = seed_run(tmp.path(), ACTIVE_RUN);
    record_run_owner(&active).expect("owner");
    let recent_name = format!("{}_recent01", chrono::Utc::now().format("%Y%m%d_%H%M%S"));
    let recent = seed_run(tmp.path(), &recent_name);
    let config = LogsGcConfig {
        max_age_days: Some(1),
        ..NO_LIMITS
    };

    prune_all_log_buckets(tmp.path(), &config, None, None);

    assert!(active.is_dir());
    assert!(recent.is_dir());
}

#[test]
fn an_active_run_survives_when_its_temporary_work_dir_is_gone() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let active = seed_run(tmp.path(), ACTIVE_RUN);
    write_work_dir_manifest(&active, &tmp.path().join("gone")).expect("manifest");
    record_run_owner(&active).expect("owner");
    prune_all_log_buckets(tmp.path(), &NO_LIMITS, None, None);
    assert!(active.join("_run/output").is_file());

    record_exited_owner(&active);
    prune_all_log_buckets(tmp.path(), &NO_LIMITS, None, None);
    assert!(!active.exists());
}

#[test]
fn a_new_run_is_active_from_creation() {
    crate::test_support::test_utils::with_isolated_home(|work| {
        let run = create_run_dir(Some(work), RunDirOptions { gc: false }).expect("run dir");
        assert!(run_is_active(&run));
        record_exited_owner(&run);
        assert!(!run_is_active(&run));
    });
}
