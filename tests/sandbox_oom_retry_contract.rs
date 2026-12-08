mod common;

use common::with_isolated_home;
use malvin::{create_run_artifacts_from_text, format_current_state, gate_iteration_oom_killed};

#[test]
fn session_log_oom_prose_does_not_trigger_retry_reason() {
    with_isolated_home(|_, _| {
        let tmp = tempfile::tempdir().expect("tempdir");
        let artifacts =
            create_run_artifacts_from_text("code", Some(tmp.path())).expect("artifacts");
        std::fs::write(
            artifacts.log_path("router"),
            "Our test output exceeded memory limit in the benchmark harness\n",
        )
        .expect("write");
        let line = format_current_state(Some(2), Some(&artifacts));
        assert!(
            !line.contains("OOM"),
            "agent transcript prose must not infer malvin OOM kills: {line}"
        );
        assert!(!gate_iteration_oom_killed(&artifacts, 1));
    });
}

#[test]
fn sandbox_oom_marker_is_iteration_scoped() {
    with_isolated_home(|_, _| {
        let tmp = tempfile::tempdir().expect("tempdir");
        let artifacts =
            create_run_artifacts_from_text("code", Some(tmp.path())).expect("artifacts");
        malvin::record_sandbox_oom_kill(
            &artifacts.run_dir,
            malvin::SandboxOomKillRecord::from_facts(
                3,
                malvin::SandboxOomKillFacts {
                    reason: malvin::OOM_REASON_MEMORY_LIMIT,
                    memory_bytes: Some(1),
                    memory_metric: Some("USS"),
                    limit_bytes: 1,
                    pgid: 1,
                },
            ),
        )
        .expect("write");
        assert!(!gate_iteration_oom_killed(&artifacts, 1));
        assert!(!gate_iteration_oom_killed(&artifacts, 2));
        assert!(gate_iteration_oom_killed(&artifacts, 3));
    });
}
