use std::path::{Path, PathBuf};

use super::super::log_gc_prune::prune_run_dirs;
use super::super::{PruneResult, prune_result_message};
use super::{MIN_ARTIFACT_BYTES, is_build_artifact, trim_build_artifacts};
use crate::config::log_gc_config::LogsGcConfig;

const OLD_RUN: &str = "20200101_000000_oldrun01";
const OLDER_RUN: &str = "20191231_000000_oldrun00";
const ARTIFACT_LEN: usize = 100_000;

fn write_with_head(path: &Path, head: &[u8], len: usize) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let mut bytes = head.to_vec();
    bytes.resize(len, b'x');
    std::fs::write(path, bytes).expect("write");
}

fn recent_run_name() -> String {
    format!("{}_recent01", chrono::Utc::now().format("%Y%m%d_%H%M%S"))
}
fn seed_run(logs: &Path, name: &str) -> PathBuf {
    let run = logs.join(name);
    write_with_head(&run.join("_run/build/lib.so"), b"\x7fELF", ARTIFACT_LEN);
    write_with_head(&run.join("_run/exp_log.md"), b"# log", 200);
    write_with_head(&run.join("_run/data.npz"), b"PK\x03\x04", ARTIFACT_LEN);
    write_with_head(&run.join("main/stdout.log"), b"log", 200);
    run
}

#[test]
fn build_artifacts_are_recognised_by_magic_or_wheel_extension() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let big = usize::try_from(MIN_ARTIFACT_BYTES).expect("fits");
    let cases: [(&str, &[u8], usize, bool); 7] = [
        ("lib.so.0", b"\x7fELF", big, true),
        ("libfoo.rlib", b"!<arch>\n", big, true),
        ("libfoo.rmeta", b"rust\0\0\0\x0a", big, true),
        ("pkg-1.0-py3-none-any.whl", b"PK\x03\x04", big, true),
        ("arrays.npz", b"PK\x03\x04", big, false),
        ("trace.jsonl", b"{\"a\":1}", big, false),
        ("small.so", b"\x7fELF", big - 1, false),
    ];
    for (name, head, len, expected) in cases {
        let path = tmp.path().join(name);
        write_with_head(&path, head, len);
        let len = u64::try_from(len).expect("fits");
        assert_eq!(is_build_artifact(&path, len), expected, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn trim_removes_only_build_output_anywhere_in_the_run_and_does_not_follow_symlinks() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = seed_run(tmp.path(), OLD_RUN);
    write_with_head(
        &run.join("work/target/lib.rlib"),
        b"!<arch>\n",
        ARTIFACT_LEN,
    );
    let outside = tmp.path().join("outside/keep.so");
    write_with_head(&outside, b"\x7fELF", ARTIFACT_LEN);
    std::os::unix::fs::symlink(tmp.path().join("outside"), run.join("_run/linked")).expect("ln");

    let freed = trim_build_artifacts(&run);

    assert_eq!(freed, 2 * u64::try_from(ARTIFACT_LEN).expect("fits"));
    assert!(!run.join("_run/build/lib.so").exists());
    assert!(!run.join("work/target/lib.rlib").exists());
    for kept in ["_run/exp_log.md", "_run/data.npz", "main/stdout.log"] {
        assert!(run.join(kept).is_file(), "{kept} must be kept");
    }
    assert!(
        outside.is_file(),
        "a symlinked directory must not be followed"
    );
}

fn byte_cap_config(max_bytes: u64) -> LogsGcConfig {
    LogsGcConfig {
        max_count: None,
        max_age_days: None,
        max_bytes: Some(max_bytes),
        trim_age_days: None,
    }
}

#[test]
fn byte_cap_trims_build_output_before_deleting_whole_runs() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let older = seed_run(tmp.path(), OLDER_RUN);
    let old = seed_run(tmp.path(), OLD_RUN);
    let recent = seed_run(tmp.path(), &recent_run_name());
    let mut runs = vec![recent.clone(), old.clone(), older.clone()];
    let per_run = super::super::log_gc_fs::dir_size(&old);
    let artifact = u64::try_from(ARTIFACT_LEN).expect("fits");
    let config = byte_cap_config(3 * per_run - artifact);

    let tally = prune_run_dirs(&mut runs, &config, None);

    assert_eq!(
        tally.removed, 0,
        "trimming one run's build output is enough"
    );
    assert_eq!(tally.freed, artifact);
    assert!(
        !older.join("_run/build/lib.so").exists(),
        "the oldest run is trimmed first"
    );
    assert!(
        old.join("_run/build/lib.so").is_file(),
        "trimming stops once under the cap"
    );
    assert!(recent.join("_run/build/lib.so").is_file());
    assert!(older.join("main/stdout.log").is_file());
}

#[test]
fn a_recent_run_loses_build_output_before_any_run_is_deleted() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let old = seed_run(tmp.path(), OLD_RUN);
    let recent = seed_run(tmp.path(), &recent_run_name());
    let mut runs = vec![recent.clone(), old.clone()];
    let per_run = super::super::log_gc_fs::dir_size(&old);
    let artifact = u64::try_from(ARTIFACT_LEN).expect("fits");

    let tally = prune_run_dirs(&mut runs, &byte_cap_config(2 * (per_run - artifact)), None);

    assert_eq!(tally.removed, 0);
    assert_eq!(tally.freed, 2 * artifact);
    for run in [old, recent] {
        assert!(!run.join("_run/build/lib.so").exists());
        assert!(run.join("main/stdout.log").is_file());
        assert!(run.join("_run/exp_log.md").is_file());
    }
}

#[test]
fn byte_cap_deletes_the_oldest_run_when_trimming_is_not_enough_and_spares_the_protected_run() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let older = seed_run(tmp.path(), OLDER_RUN);
    let old = seed_run(tmp.path(), OLD_RUN);
    let recent = seed_run(tmp.path(), &recent_run_name());
    let mut runs = vec![recent.clone(), old.clone(), older.clone()];
    let per_run = super::super::log_gc_fs::dir_size(&old);
    let artifact = u64::try_from(ARTIFACT_LEN).expect("fits");

    let config = byte_cap_config(per_run - artifact);

    let tally = prune_run_dirs(&mut runs, &config, Some(recent.as_path()));

    assert!(
        recent.join("_run/build/lib.so").is_file(),
        "the protected run is never trimmed"
    );
    assert!(!older.exists(), "the oldest run is deleted first");
    assert_eq!(tally.removed, 1);
    assert!(old.join("main/stdout.log").is_file());
}

#[test]
fn prune_message_reports_trimming_even_when_no_run_was_removed() {
    let none = PruneResult {
        removed: 0,
        freed: 0,
        ..PruneResult::default()
    };
    assert_eq!(prune_result_message(none), None);
    let trimmed = PruneResult {
        removed: 0,
        freed: 2048,
        ..PruneResult::default()
    };
    let message = prune_result_message(trimmed).expect("message");
    assert!(
        message.starts_with("Removed rebuildable build output"),
        "{message}"
    );
    let pruned = PruneResult {
        removed: 2,
        freed: 2048,
        ..PruneResult::default()
    };
    let message = prune_result_message(pruned).expect("message");
    assert!(message.starts_with("Pruned 2 run log(s)"), "{message}");
}
