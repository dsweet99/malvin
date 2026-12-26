use std::path::{Path, PathBuf};

use super::super::log_gc_buckets::run_gc_pass;
use super::super::{PruneResult, prune_logs_after_run_created, trim_result_message};
use super::{MAX_UNNAMED_FILE_BYTES, TRIM_MARKER, is_run_record};
use crate::config::log_gc_config::LogsGcConfig;
use crate::workspace::run_owner::{record_exited_owner, record_run_owner};
use crate::workspace::workspace_paths::write_work_dir_manifest;

const OLD_RUN: &str = "20200101_000000_oldrun01";
const TRIM_AGE_DAYS: u64 = 7;
const TRIM_ONLY: LogsGcConfig = LogsGcConfig {
    max_count: None,
    max_age_days: None,
    max_bytes: None,
    trim_age_days: Some(TRIM_AGE_DAYS),
};

fn limit() -> usize {
    usize::try_from(MAX_UNNAMED_FILE_BYTES).expect("fits")
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, bytes).expect("write");
}

fn seed_run(logs: &Path, name: &str) -> PathBuf {
    let run = logs.join("bucket").join(name);
    write(&run.join("_run/data.bin"), b"\0data");
    record_exited_owner(&run);
    run
}

fn run_name_aged(age: chrono::Duration) -> String {
    let started = chrono::Utc::now() - age;
    format!("{}_agedrun1", started.format("%Y%m%d_%H%M%S"))
}

fn trimmed_bytes(logs: &Path, config: &LogsGcConfig, protect: Option<&Path>) -> u64 {
    run_gc_pass(logs, config, protect, None).trimmed
}

#[test]
fn files_that_are_not_records_survive_only_if_small_and_text() {
    let mut nul_at_end = vec![b'x'; limit()];
    nul_at_end[limit() - 1] = 0;
    let cases: [(&str, Vec<u8>, bool); 8] = [
        ("_run/at_limit.txt", vec![b'x'; limit()], true),
        ("_run/over_limit.txt", vec![b'x'; limit() + 1], false),
        ("_run/empty", Vec::new(), true),
        ("_run/unicode.txt", "naïve ✓".into(), true),
        ("_run/nul_at_end", nul_at_end, false),
        ("_run/latin1.txt", b"na\xefve".to_vec(), false),
        ("scratch/deep/dir/big.csv", vec![b'1'; limit() + 1], false),
        ("top.bin", b"\0".to_vec(), false),
    ];
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = tmp.path().join("bucket").join(OLD_RUN);
    let mut expected_freed = 0;
    for (name, bytes, keep) in &cases {
        write(&run.join(name), bytes);
        if !keep {
            expected_freed += u64::try_from(bytes.len()).expect("fits");
        }
    }
    assert_eq!(trimmed_bytes(tmp.path(), &TRIM_ONLY, None), expected_freed);
    for (name, _, keep) in &cases {
        assert_eq!(run.join(name).is_file(), *keep, "{name}");
    }
    assert!(!run.join("scratch").exists(), "emptied directories go too");
}

#[test]
fn records_survive_at_any_size() {
    let records = [
        "plan_ab12c.md",
        "report.md",
        "notes.md",
        "command.log",
        "router_1.log",
        "prompts.log",
        "malvin_error.log",
        "quality_gates.log",
        "run_timing.json",
        "request_summary.txt",
        "status_summary.txt",
        "sandbox_oom.json",
        "main/stdout.log",
        "main/trace.jsonl",
        "main/tool_io.jsonl",
        "_run/exp_log_20200101_000000_oldrun01_g1.md",
        "_run/understanding.md",
    ];
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = tmp.path().join("bucket").join(OLD_RUN);
    for name in records {
        write(&run.join(name), &vec![b'x'; limit() + 1]);
    }
    assert_eq!(trimmed_bytes(tmp.path(), &TRIM_ONLY, None), 0);
    for name in records {
        assert!(run.join(name).is_file(), "{name}");
    }
}

#[test]
fn a_record_name_elsewhere_in_the_run_is_not_a_record() {
    for name in [
        "_run/copy/main/stdout.log",
        "_run/command.log",
        "_run/report.md",
        "main/notes.md",
        "router_1.log/data",
        "exp_log_x.md.bin",
        "router_1.txt",
    ] {
        assert!(!is_run_record(Path::new(name)), "{name}");
    }
    assert!(is_run_record(Path::new("work_dir")));
    assert!(is_run_record(Path::new("owner.pid")));
}

#[test]
fn only_runs_older_than_the_trim_age_are_trimmed() {
    let age = chrono::Duration::days(i64::try_from(TRIM_AGE_DAYS).expect("fits"));
    let margin = chrono::Duration::hours(1);
    for (run_age, trimmed) in [(age - margin, false), (age + margin, true)] {
        let tmp = tempfile::tempdir().expect("tempdir");
        let run = seed_run(tmp.path(), &run_name_aged(run_age));
        trimmed_bytes(tmp.path(), &TRIM_ONLY, None);
        assert_eq!(!run.join("_run/data.bin").exists(), trimmed, "{run_age}");
    }
}

#[test]
fn active_protected_and_disabled_runs_are_not_trimmed() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = seed_run(tmp.path(), OLD_RUN);
    let disabled = LogsGcConfig {
        trim_age_days: None,
        ..TRIM_ONLY
    };
    assert_eq!(trimmed_bytes(tmp.path(), &disabled, None), 0);
    assert_eq!(trimmed_bytes(tmp.path(), &TRIM_ONLY, Some(&run)), 0);
    record_run_owner(&run).expect("owner");
    assert_eq!(trimmed_bytes(tmp.path(), &TRIM_ONLY, None), 0);
    assert!(run.join("_run/data.bin").is_file());

    record_exited_owner(&run);
    assert_eq!(trimmed_bytes(tmp.path(), &TRIM_ONLY, None), 5);
    assert!(!run.join("_run/data.bin").exists());
}

#[test]
fn trimming_can_bring_a_folder_under_its_size_limit_without_deleting_runs() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = seed_run(tmp.path(), OLD_RUN);
    write(&run.join("_run/index.bin"), &vec![0; 2 * limit()]);
    let config = LogsGcConfig {
        max_bytes: Some(MAX_UNNAMED_FILE_BYTES),
        ..TRIM_ONLY
    };
    let tally = run_gc_pass(tmp.path(), &config, None, None);
    assert_eq!(tally.removed, 0);
    assert!(run.is_dir());
}

#[test]
fn a_trimmed_run_is_marked_and_not_examined_again() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = seed_run(tmp.path(), OLD_RUN);
    trimmed_bytes(tmp.path(), &TRIM_ONLY, None);
    let marker = std::fs::read_to_string(run.join(TRIM_MARKER)).expect("marker");
    assert!(marker.contains("deleted 1 files (5 bytes)"), "{marker}");

    write(&run.join("later.bin"), b"\0");
    assert_eq!(trimmed_bytes(tmp.path(), &TRIM_ONLY, None), 0);
    assert!(run.join("later.bin").is_file());
}

#[cfg(unix)]
#[test]
fn symlinks_are_kept_and_not_followed() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = seed_run(tmp.path(), OLD_RUN);
    let outside = tempfile::tempdir().expect("outside");
    let target = outside.path().join("data.bin");
    write(&target, b"\0");
    std::os::unix::fs::symlink(outside.path(), run.join("dir_link")).expect("ln");
    std::os::unix::fs::symlink(&target, run.join("file_link")).expect("ln");

    trimmed_bytes(tmp.path(), &TRIM_ONLY, None);

    assert!(target.is_file());
    assert!(run.join("dir_link").is_symlink());
    assert!(run.join("file_link").is_symlink());
}

#[cfg(unix)]
#[test]
fn a_run_that_could_not_be_fully_trimmed_is_retried() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().expect("tempdir");
    let run = seed_run(tmp.path(), OLD_RUN);
    let locked = run.join("locked");
    write(&locked.join("data.bin"), b"\0");
    let set_mode = |mode| {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode)).expect("chmod");
    };
    set_mode(0o555);
    let first = trimmed_bytes(tmp.path(), &TRIM_ONLY, None);
    set_mode(0o755);
    assert_eq!(first, 5, "other files are still trimmed");
    assert!(!run.join(TRIM_MARKER).exists());

    assert_eq!(trimmed_bytes(tmp.path(), &TRIM_ONLY, None), 1);
    assert!(run.join(TRIM_MARKER).is_file());
}

#[test]
fn default_trim_age_trims_old_runs_but_never_the_workspace() {
    crate::test_support::test_utils::with_isolated_home(|work| {
        let project_file = work.join("data.bin");
        write(&project_file, b"\0");
        let run = crate::malvin_logs_root(work).join(run_name_aged(chrono::Duration::days(8)));
        write(&run.join("_run/data.bin"), &[0; 2000]);
        write(
            &crate::malvin_home_config_path(),
            b"[logs]\nmax_bytes = \"1000B\"\n",
        );
        write_work_dir_manifest(&run, work).expect("manifest");

        prune_logs_after_run_created(work, &work.join("no_active_run"));

        assert!(!run.join("_run/data.bin").exists());
        assert!(run.join("work_dir").is_file());
        assert!(project_file.is_file());
    });
}

#[test]
fn trimming_has_its_own_result_line() {
    let message = |trimmed| {
        trim_result_message(PruneResult {
            trimmed,
            ..PruneResult::default()
        })
    };
    assert_eq!(message(0), None);
    let text = message(2048).expect("message");
    assert!(text.starts_with("Trimmed large and binary files"), "{text}");
}
