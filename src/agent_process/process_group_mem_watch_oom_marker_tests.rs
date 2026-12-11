use super::record_sandbox_oom_marker;
use crate::agent_process::sandbox_oom::{
    OOM_REASON_MEASUREMENT_FAIL_CLOSED, SandboxOomKillFacts, gate_iteration_oom_killed,
};
use crate::artifacts::create_run_artifacts_from_text;

#[cfg(unix)]
#[test]
fn record_sandbox_oom_marker_noops_without_run_dir() {
    record_sandbox_oom_marker(
        None,
        0,
        SandboxOomKillFacts {
            reason: OOM_REASON_MEASUREMENT_FAIL_CLOSED,
            memory_bytes: None,
            memory_metric: None,
            limit_bytes: 1,
            pgid: 1,
        },
    );
}
#[cfg(unix)]
#[test]
fn record_sandbox_oom_marker_writes_iteration_zero_outside_gate_loop() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        let tmp = tempfile::tempdir().expect("tempdir");
        let artifacts =
            create_run_artifacts_from_text("code", Some(tmp.path())).expect("artifacts");
        record_sandbox_oom_marker(
            Some(&artifacts.run_dir),
            0,
            SandboxOomKillFacts {
                reason: OOM_REASON_MEASUREMENT_FAIL_CLOSED,
                memory_bytes: None,
                memory_metric: None,
                limit_bytes: 1,
                pgid: 1,
            },
        );
        assert!(gate_iteration_oom_killed(&artifacts, 0));
        let text = std::fs::read_to_string(artifacts.sandbox_oom_json_path()).expect("read");
        assert!(text.contains(OOM_REASON_MEASUREMENT_FAIL_CLOSED));
    });
}
#[cfg(unix)]
#[test]
fn record_sandbox_oom_marker_writes_fail_closed_reason() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    let _saved_env = crate::test_support::test_utils::SavedEnvVars::capture(&[
        "HOME",
        crate::MALVIN_TEST_ALLOW_HOME_CONFIG_MUTATION,
    ]);
    let home = tempfile::tempdir().expect("home");
    crate::test_support::test_utils::set_test_home_env(home.path());
    let tmp = tempfile::tempdir().expect("tempdir");
    let artifacts = create_run_artifacts_from_text("code", Some(tmp.path())).expect("artifacts");
    record_sandbox_oom_marker(
        Some(&artifacts.run_dir),
        1,
        SandboxOomKillFacts {
            reason: OOM_REASON_MEASUREMENT_FAIL_CLOSED,
            memory_bytes: None,
            memory_metric: None,
            limit_bytes: 512,
            pgid: 7,
        },
    );
    assert!(gate_iteration_oom_killed(&artifacts, 1));
    let text = std::fs::read_to_string(artifacts.sandbox_oom_json_path()).expect("read");
    assert!(text.contains(OOM_REASON_MEASUREMENT_FAIL_CLOSED));
}
