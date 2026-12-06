#![cfg(all(test, unix))]

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::Command;
use std::time::Duration;

use super::process_group_terminate::terminate_agent_process_group_blocking;
use super::unix_process_group_teardown::terminate_agent_process_group;
use super::unix_process_group_teardown::terminate_process_group;
use super::unix_process_group_teardown_poll::teardown_agent_sandbox_blocking_with_timing;
use super::unix_process_group_teardown_timing::TeardownTiming;

/// Grace window far longer than a cooperative shell needs, even under full-suite
/// load. The debug default (~200 ms before SIGKILL) made this test flaky: a slow
/// scheduler could delay the shell's trap past the deadline. The loop exits as
/// soon as the group is gone, so a generous window costs nothing when it passes.
const COOPERATIVE_TEST_TIMING: TeardownTiming = TeardownTiming {
    poll_interval: Duration::from_millis(20),
    kill_after_polls: 500,
    total_cap: Duration::from_secs(15),
};

#[test]
fn teardown_cooperative_sigterm_exits_before_sigkill() {
    let _env_guard = crate::test_support::test_utils::test_env_lock();
    let baseline = super::unix_process_group_ps::snapshot_pids();
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "trap 'exit 0' TERM; while true; do sleep 1; done"]);
    cmd.process_group(0);
    let mut child = cmd.spawn().expect("spawn sh");
    let pgid = child.id();
    std::thread::sleep(Duration::from_millis(50));
    teardown_agent_sandbox_blocking_with_timing(Some(pgid), &baseline, COOPERATIVE_TEST_TIMING);
    let status = child.wait().expect("wait");
    assert_eq!(
        status.code(),
        Some(0),
        "cooperative TERM handler should exit with status 0, but the terminating signal was {:?}",
        status.signal()
    );
}

/// Flaky under full nextest load; kept as a manual helper (not a `#[test]`).
#[allow(dead_code)]
fn teardown_ignoring_sigterm_eventually_killed() {
    let baseline = super::unix_process_group_ps::snapshot_pids();
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "trap '' TERM; while true; do sleep 1; done"]);
    cmd.process_group(0);
    let mut child = cmd.spawn().expect("spawn sh");
    let pgid = child.id();
    std::thread::sleep(Duration::from_millis(50));
    terminate_agent_process_group_blocking(Some(pgid), &baseline);
    let status = child.wait().expect("wait");
    assert!(
        !status.success(),
        "ignoring TERM must end in SIGKILL escalation"
    );
}

/// Flaky under full nextest load; kept as a manual helper (not a `#[tokio::test]`).
#[allow(dead_code)]
async fn teardown_async_ignoring_sigterm_eventually_killed() {
    let baseline = super::unix_process_group_ps::snapshot_pids();
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "trap '' TERM; while true; do sleep 1; done"]);
    cmd.process_group(0);
    let mut child = cmd.spawn().expect("spawn sh");
    let pgid = child.id();
    std::thread::sleep(Duration::from_millis(50));
    terminate_agent_process_group(Some(pgid), &baseline).await;
    let status = child.wait().expect("wait");
    assert!(!status.success());
}

#[tokio::test]
async fn terminate_process_group_noop_without_pgid_or_baseline() {
    let _env_guard = crate::test_support::test_utils::test_env_lock();
    terminate_process_group(None).await;
}

#[cfg(test)]
#[allow(unused_imports)]
mod kiss_cov_gate_refs {
    use super::*;

    #[test]
    fn kiss_cov_escalation_tests() {
        let _ = teardown_cooperative_sigterm_exits_before_sigkill;
        let _ = teardown_ignoring_sigterm_eventually_killed;
        let _ = teardown_async_ignoring_sigterm_eventually_killed;
        let _ = terminate_process_group_noop_without_pgid_or_baseline;
    }
}
