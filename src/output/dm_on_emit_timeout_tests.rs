use std::time::{Duration, Instant};

use super::{notify_completed_direct_messages, with_dm_on_emit};
use crate::output::{
    DM_END, DM_START, STDOUT_LOG_TEST_LOCK, clear_captured_stderr_lines, set_stdout_log_path,
    take_captured_stderr_lines,
};

fn fenced(body: &str) -> String {
    format!("{DM_START}\n{body}\n{DM_END}\n")
}

fn run_logged(template: &str, timeout: Duration) -> (Duration, String, String) {
    let _log = STDOUT_LOG_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().expect("temp");
    let log = dir.path().join("stdout.log");
    set_stdout_log_path(Some(log.clone()));
    clear_captured_stderr_lines();
    let started = Instant::now();
    with_dm_on_emit(template, Some(timeout), || {
        notify_completed_direct_messages(&fenced("x"));
    });
    let elapsed = started.elapsed();
    set_stdout_log_path(None);
    let warned = take_captured_stderr_lines().join("\n");
    (
        elapsed,
        warned,
        std::fs::read_to_string(&log).unwrap_or_default(),
    )
}

#[test]
fn a_backgrounded_job_holding_the_pipes_does_not_stall_the_hook() {
    let (elapsed, warned, logged) = run_logged("echo started; sleep 4 &", Duration::from_secs(3));
    assert!(
        elapsed < Duration::from_secs(2),
        "hook stalled for {elapsed:?}"
    );
    assert!(!warned.contains("timed out"), "{warned}");
    assert!(logged.contains("dm-hook|started"), "{logged}");
}

#[test]
fn a_backgrounded_job_cannot_extend_the_timeout() {
    let (elapsed, warned, _) = run_logged("sleep 4 & sleep 4", Duration::from_millis(300));
    assert!(
        elapsed < Duration::from_secs(2),
        "timeout overran: {elapsed:?}"
    );
    assert!(warned.contains("timed out after 300ms"), "{warned}");
}

#[test]
fn a_timed_out_hook_logs_the_output_it_had_written() {
    let template = "echo PARTIAL_STDOUT; echo PARTIAL_STDERR >&2; sleep 5";
    let (_, warned, logged) = run_logged(template, Duration::from_millis(500));
    assert!(warned.contains("timed out"), "{warned}");
    assert!(logged.contains("dm-hook|PARTIAL_STDOUT"), "{logged}");
    assert!(logged.contains("dm-hook|PARTIAL_STDERR"), "{logged}");
}

#[test]
fn the_hook_log_keeps_only_a_bounded_prefix_of_each_stream() {
    let template = "head -c 1200000 /dev/zero | tr '\\0' x >&2";
    let (_, _, logged) = run_logged(template, Duration::from_secs(10));
    assert!(logged.len() < 64 * 1024, "logged {} bytes", logged.len());
    assert!(logged.contains("more bytes not logged"), "tail missing");
}
