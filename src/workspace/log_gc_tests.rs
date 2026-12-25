use super::log_gc_prune::{
    mtime_as_utc, needs_prune, over_age_limit, over_byte_cap, prune_run_dirs,
};
use super::*;
use crate::config::log_gc_config::{
    LogsGcConfig, load_logs_gc_config, parse_byte_size, parse_logs_gc_config, parse_max_bytes_value,
};
use crate::test_support::test_utils::TestLogsBucket;

const RUN_OLDEST: &str = "20260101_000000_aaaaaaa1";
const RUN_MID: &str = "20260102_000000_bbbbbbb2";
const RUN_NEWEST: &str = "20260103_000000_ccccccc3";
const RUN_OLD_AGE: &str = "20200101_000000_oldrun01";

fn config_no_count_cap() -> LogsGcConfig {
    LogsGcConfig {
        max_count: None,
        max_age_days: None,
        max_bytes: None,
        trim_age_days: None,
    }
}

fn parse_byte_size_accepts_binary_units() {
    assert_eq!(parse_byte_size("2GiB"), Some(2 * 1024_u64.pow(3)));
    assert_eq!(parse_byte_size("512MiB"), Some(512 * 1024_u64.pow(2)));
    assert_eq!(parse_byte_size("1KiB"), Some(1024));
    assert_eq!(parse_byte_size("100B"), Some(100));
}

fn parse_byte_size_rejects_invalid() {
    assert!(parse_byte_size("").is_none());
    assert!(parse_byte_size("nope").is_none());
}

fn run_dir_timestamp_parses_dirnames() {
    let ts = run_dir_timestamp("20260524_173353_kmdb83bt").expect("ts");
    assert_eq!(ts.format("%Y%m%d_%H%M%S").to_string(), "20260524_173353");
    // A multibyte character straddling byte 15 must yield None, not a panic.
    let straddling = format!("{}é{}", "a".repeat(14), "b".repeat(8));
    assert!(run_dir_timestamp(&straddling).is_none());
    assert!(!is_run_log_dir_name(&straddling));
}

fn is_run_log_dir_name_matches_malvin_run_dirs() {
    assert!(is_run_log_dir_name("20260524_173353_kmdb83bt"));
    assert!(is_run_log_dir_name(RUN_NEWEST));
    assert!(!is_run_log_dir_name("hand_notes"));
    assert!(!is_run_log_dir_name("20260103_000000"));
    assert!(!is_run_log_dir_name("20260103_000000_ccc"));
    let fresh = crate::workspace::run_id::build_identifier();
    assert!(is_run_log_dir_name(&fresh), "{fresh}");
    let age = chrono::Utc::now() - run_dir_timestamp(&fresh).expect("stamp");
    assert!(age.num_seconds().abs() < 5, "{fresh} parsed as {age:?} old");
}

fn load_logs_gc_config_uses_defaults_when_missing() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        let cfg = load_logs_gc_config();
        assert_eq!(cfg, LogsGcConfig::default());
    });
}

fn parse_logs_gc_config_reads_toml() {
    let cfg =
        parse_logs_gc_config("[logs]\nmax_count = 500\nmax_age_days = 7\nmax_bytes = \"1MiB\"\n")
            .expect("parse");
    assert_eq!(cfg.max_count, Some(500));
    assert_eq!(cfg.max_age_days, Some(7));
    assert_eq!(cfg.max_bytes, parse_byte_size("1MiB"));
}

fn log_gc_helpers_cover_policy_edges() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let old = tmp.path().join(RUN_OLD_AGE);
    std::fs::create_dir_all(&old).expect("mkdir");
    std::fs::write(old.join("nested.log"), "x").expect("write");
    let runs = vec![old.clone()];
    let total = dir_size(&old);
    let config = LogsGcConfig {
        max_count: None,
        max_age_days: Some(30),
        max_bytes: Some(0),
        trim_age_days: None,
    };
    assert!(over_byte_cap(total, Some(0)));
    assert!(!over_byte_cap(total, None));
    assert!(over_age_limit(runs.last(), config.max_age_days));
    assert!(needs_prune(&runs, total, &config));
    assert_eq!(
        dir_size(&old),
        dir_size_inner(&old).expect("dir_size_inner")
    );
    assert!(mtime_as_utc(&old).is_some());
    assert_eq!(
        parse_max_bytes_value(&toml::Value::String(String::new())).expect("empty"),
        None
    );
    crate::test_support::test_utils::with_isolated_home(|work| {
        let protect = work.join("__no_active_run__");
        prune_logs_after_run_created(work, &protect);
    });
}

fn parse_logs_gc_config_warns_on_invalid_max_bytes() {
    let cfg = parse_logs_gc_config("[logs]\nmax_count = 0\nmax_bytes = \"bad\"\n")
        .expect("a bad max_bytes falls back for that key only");
    assert_eq!(cfg.max_bytes, LogsGcConfig::default().max_bytes);
    assert_eq!(cfg.max_count, None);
}

fn writable_logs_root_or_skip(name: &str) -> Option<TestLogsBucket> {
    let guard = TestLogsBucket::new(name);
    match std::fs::create_dir_all(guard.bucket()) {
        Ok(()) => Some(guard),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem
            ) =>
        {
            eprintln!("skipping log-GC filesystem test: log root unavailable: {error}");
            None
        }
        Err(error) => panic!("mkdir: {error}"),
    }
}

fn prune_keeps_dated_run_when_arbitrary_subdir_would_sort_newer() {
    let Some(guard) = writable_logs_root_or_skip("log-gc-keeps-dated-run") else {
        return;
    };
    let logs = guard.bucket();
    std::fs::create_dir_all(logs.join("hand_notes")).expect("mkdir");
    std::fs::create_dir_all(logs.join(RUN_NEWEST)).expect("run dir");
    let mut runs = list_run_dirs(logs);
    runs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    prune_run_dirs(&mut runs, &config_no_count_cap(), None);
    assert!(
        logs.join(RUN_NEWEST).is_dir(),
        "GC must not remove dated run dirs in favor of arbitrary log subdirs"
    );
    assert!(logs.join("hand_notes").is_dir());
}

fn prune_leaves_non_run_log_subdirs_untouched() {
    let Some(guard) = writable_logs_root_or_skip("log-gc-non-run-subdirs") else {
        return;
    };
    let logs = guard.bucket();
    std::fs::create_dir_all(logs.join("hand_notes")).expect("mkdir");
    let mut runs = list_run_dirs(logs);
    runs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    prune_run_dirs(&mut runs, &config_no_count_cap(), None);
    assert!(logs.join("hand_notes").is_dir());
}

fn prune_removes_run_dir_when_over_age_limit() {
    let Some(guard) = writable_logs_root_or_skip("log-gc-age-limit") else {
        return;
    };
    let logs = guard.bucket();
    let old = logs.join(RUN_OLD_AGE);
    std::fs::create_dir_all(&old).expect("mkdir");
    let mut runs = list_run_dirs(logs);
    runs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    let config = LogsGcConfig {
        max_count: None,
        max_age_days: Some(30),
        max_bytes: None,
        trim_age_days: None,
    };
    let removed = prune_run_dirs(&mut runs, &config, None).removed;
    assert_eq!(removed, 1);
    assert!(!old.exists());
}

fn two_run_dirs_with_payload(logs: &std::path::Path, bytes_each: usize) -> (PathBuf, PathBuf) {
    let old = logs.join(RUN_OLDEST);
    let new = logs.join(RUN_NEWEST);
    std::fs::create_dir_all(&old).expect("mkdir old");
    std::fs::create_dir_all(&new).expect("mkdir new");
    let payload = vec![0u8; bytes_each];
    std::fs::write(old.join("payload"), &payload).expect("write old");
    std::fs::write(new.join("payload"), &payload).expect("write new");
    (old, new)
}

fn prune_removes_oldest_when_over_byte_cap() {
    let Some(guard) = writable_logs_root_or_skip("log-gc-byte-cap") else {
        return;
    };
    let logs = guard.bucket();
    let (old, new) = two_run_dirs_with_payload(logs, 2000);
    let mut runs = list_run_dirs(logs);
    runs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    let config = LogsGcConfig {
        max_count: None,
        max_age_days: None,
        max_bytes: Some(3000),
        trim_age_days: None,
    };
    let removed = prune_run_dirs(&mut runs, &config, None).removed;
    assert_eq!(removed, 1);
    assert!(!old.exists());
    assert!(new.is_dir());
}

#[cfg(unix)]
fn undeletable_oldest_run_fixture() -> Option<(TestLogsBucket, PathBuf, PathBuf)> {
    use std::os::unix::fs::PermissionsExt;

    let guard = writable_logs_root_or_skip("log-gc-undeletable")?;
    let logs = guard.bucket().to_path_buf();
    let oldest = logs.join(RUN_OLDEST);
    for name in [RUN_OLDEST, RUN_MID, RUN_NEWEST] {
        std::fs::create_dir_all(logs.join(name)).expect("run dir");
        std::fs::write(logs.join(name).join("payload"), vec![0u8; 600]).expect("write");
    }
    std::fs::set_permissions(&oldest, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    Some((guard, logs, oldest))
}

#[cfg(unix)]
fn prune_aborts_when_delete_fails_and_limits_still_exceeded() {
    use std::os::unix::fs::PermissionsExt;

    let Some((_guard, logs, oldest)) = undeletable_oldest_run_fixture() else {
        return;
    };
    let mut runs = list_run_dirs(&logs);
    runs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    let config = LogsGcConfig {
        max_count: None,
        max_age_days: None,
        max_bytes: Some(1000),
        trim_age_days: None,
    };
    let tally = prune_run_dirs(&mut runs, &config, None);

    std::fs::set_permissions(&oldest, std::fs::Permissions::from_mode(0o700)).expect("restore");
    assert!(tally.aborted, "an undeletable run must abort the prune");
    assert_eq!(tally.removed, 0);
    assert_eq!(
        list_run_dirs(&logs).len(),
        3,
        "after a failed delete, GC must not fall through to newer runs"
    );
}

#[test]
fn kiss_bundled_log_gc_tests() {
    parse_byte_size_accepts_binary_units();
    parse_byte_size_rejects_invalid();
    run_dir_timestamp_parses_dirnames();
    is_run_log_dir_name_matches_malvin_run_dirs();
    load_logs_gc_config_uses_defaults_when_missing();
    parse_logs_gc_config_reads_toml();
    log_gc_helpers_cover_policy_edges();
    parse_logs_gc_config_warns_on_invalid_max_bytes();
    prune_keeps_dated_run_when_arbitrary_subdir_would_sort_newer();
    prune_leaves_non_run_log_subdirs_untouched();
    prune_removes_run_dir_when_over_age_limit();
    prune_removes_oldest_when_over_byte_cap();
    prune_aborts_when_delete_fails_and_limits_still_exceeded();
}

#[test]
fn huge_max_age_days_keeps_runs_instead_of_panicking() {
    let old = PathBuf::from(RUN_OLD_AGE);
    for max_age_days in [100_000_000, 1_000_000_000_000_000, u64::MAX] {
        let over = std::panic::catch_unwind(|| over_age_limit(Some(&old), Some(max_age_days)));
        assert_eq!(
            over.ok(),
            Some(false),
            "max_age_days = {max_age_days} must keep the run, not panic"
        );
    }
}
