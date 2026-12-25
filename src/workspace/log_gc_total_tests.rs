use std::path::{Path, PathBuf};

use super::log_gc_buckets::prune_all_log_buckets;
use super::log_gc_prune::PruneTally;
use crate::config::log_gc_config::LogsGcConfig;
use crate::workspace::run_owner::record_run_owner;
use crate::workspace::workspace_paths::write_work_dir_manifest;

const RUN_BYTES: usize = 1000;
const OLDEST: &str = "20200101_000000_aaaaaaa1";
const OLDER: &str = "20200102_000000_bbbbbbb2";
const NEWER: &str = "20200103_000000_ccccccc3";
const NEWEST: &str = "20200104_000000_ddddddd4";

fn seed_run(logs: &Path, bucket: &str, name: &str) -> PathBuf {
    let run = logs.join(bucket).join(name);
    std::fs::create_dir_all(&run).expect("mkdir");
    std::fs::write(run.join("payload"), vec![0u8; RUN_BYTES]).expect("write");
    run
}

fn cap_of_runs(runs: usize) -> LogsGcConfig {
    LogsGcConfig {
        max_count: None,
        max_age_days: None,
        max_bytes: Some(u64::try_from(runs * RUN_BYTES).expect("fits")),
        trim_age_days: None,
    }
}

#[test]
fn the_size_limit_applies_to_all_workspaces_together_and_deletes_the_oldest_runs_first() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let logs = tmp.path();
    let newer = seed_run(logs, "b", NEWER);
    let oldest = seed_run(logs, "a", OLDEST);
    let newest = seed_run(logs, "a", NEWEST);
    let older = seed_run(logs, "c", OLDER);

    let tally = prune_all_log_buckets(logs, &cap_of_runs(2), None, None);

    assert_eq!(tally.removed, 2);
    assert!(!oldest.exists() && !older.exists());
    assert!(newer.is_dir() && newest.is_dir());
    assert!(!logs.join("c").exists(), "an emptied folder is removed");
}

#[test]
fn nothing_is_deleted_or_trimmed_while_all_logs_together_fit() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let logs = tmp.path();
    let runs = [
        seed_run(logs, "a", OLDEST),
        seed_run(logs, "a", OLDER),
        seed_run(logs, "orphan", NEWER),
    ];
    write_work_dir_manifest(&runs[2], &logs.join("gone")).expect("manifest");
    let manifest = std::fs::metadata(runs[2].join("work_dir")).expect("meta");
    let total = u64::try_from(3 * RUN_BYTES).expect("fits") + manifest.len();
    let strict = |max_bytes| LogsGcConfig {
        max_count: Some(0),
        max_age_days: Some(1),
        max_bytes,
        trim_age_days: Some(1),
    };

    for max_bytes in [None, Some(total)] {
        let tally = prune_all_log_buckets(logs, &strict(max_bytes), None, None);
        assert_eq!(tally, PruneTally::default(), "{max_bytes:?}");
        assert!(runs.iter().all(|run| run.join("payload").is_file()));
    }

    let tally = prune_all_log_buckets(logs, &strict(Some(total - 1)), None, None);
    assert_eq!(tally.removed, 3, "one byte over the limit starts gc");
}

#[test]
fn runs_in_progress_do_not_count_toward_the_total() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let logs = tmp.path();
    let finished = seed_run(logs, "a", OLDEST);
    let current = seed_run(logs, "a", NEWEST);
    let active = seed_run(logs, "b", OLDER);
    record_run_owner(&active).expect("owner");

    let config = LogsGcConfig {
        max_age_days: Some(1),
        ..cap_of_runs(1)
    };
    let tally = prune_all_log_buckets(logs, &config, Some(&current), None);

    assert_eq!(tally, PruneTally::default());
    assert!(finished.is_dir() && current.is_dir() && active.is_dir());
}

#[cfg(unix)]
#[test]
fn an_undeletable_run_does_not_cost_other_workspaces_their_runs() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().expect("tempdir");
    let logs = tmp.path();
    let stuck = seed_run(logs, "a", OLDEST);
    let others = [seed_run(logs, "b", OLDER), seed_run(logs, "c", NEWER)];
    let set_mode = |mode| {
        std::fs::set_permissions(&stuck, std::fs::Permissions::from_mode(mode)).expect("chmod");
    };
    set_mode(0o500);
    let writable_anyway = std::fs::write(stuck.join("probe"), b"").is_ok();

    let tally = prune_all_log_buckets(logs, &cap_of_runs(1), None, None);

    if writable_anyway {
        return;
    }
    set_mode(0o700);
    assert!(tally.aborted);
    assert_eq!(tally.removed, 0);
    assert!(others.iter().all(|run| run.is_dir()));
}
