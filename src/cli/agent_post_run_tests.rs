use std::path::PathBuf;

use malvin::agent_post_run::{
    PostRunError, merge_agent_and_timing_results,
    merge_agent_with_workspace_session_restore_and_check_abort, prefer_primary_over_secondary,
};

fn abort_result_path(dir: &tempfile::TempDir) -> PathBuf {
    let result = dir.path().join("result.md");
    std::fs::write(&result, "ABORT: stop\n").unwrap();
    result
}

fn merge_timing_ok_agent_ok_propagates_timing_err() {
    assert_eq!(
        merge_agent_and_timing_results(Ok(()), Err(std::io::Error::other("disk"))),
        Err("disk".to_string())
    );
}

fn merge_timing_ok_agent_err_drops_timing_result() {
    assert_eq!(
        merge_agent_and_timing_results(Err("acp".into()), Err(std::io::Error::other("disk"))),
        Err("acp".into())
    );
}

fn merge_both_ok() {
    assert_eq!(merge_agent_and_timing_results(Ok(()), Ok(())), Ok(()));
}

fn prefer_primary_appends_secondary_error_when_primary_fails() {
    assert_eq!(
        prefer_primary_over_secondary(Err("wf".into()), Err("end".into()), "end coder session"),
        Err("wf; end coder session: end".into())
    );
}

fn prefer_primary_surfaces_secondary_when_primary_ok() {
    assert_eq!(
        prefer_primary_over_secondary(Ok(()), Err("restore".into()), "x"),
        Err("restore".into())
    );
}

fn prefer_primary_ok_when_both_ok() {
    assert_eq!(prefer_primary_over_secondary(Ok(()), Ok(()), "x"), Ok(()));
}

fn prefer_primary_surfaces_primary_when_secondary_ok() {
    assert_eq!(
        prefer_primary_over_secondary(Err("wf".into()), Ok(()), "x"),
        Err("wf".into())
    );
}

fn post_run_error_text_keeps_the_established_wording() {
    let restore = PostRunError::RestoreFailed {
        agent: Some("wf failed".into()),
        restore: "malvin_checks restore: denied".into(),
    };
    assert_eq!(
        restore.to_string(),
        "wf failed; workspace session restore failed: malvin_checks restore: denied"
    );
    let aborted = PostRunError::Aborted {
        reason: "stop".into(),
        detail: Some(Box::new(restore)),
    };
    assert_eq!(
        aborted.to_string(),
        "ABORT: stop; wf failed; workspace session restore failed: malvin_checks restore: denied"
    );
}

fn only_agent_failures_are_fallback_candidates() {
    assert_eq!(
        PostRunError::Agent("git restore: x".into()).fallback_candidate(),
        Some("git restore: x")
    );
    let restore = PostRunError::RestoreFailed {
        agent: Some("Insufficient funds".into()),
        restore: "disk".into(),
    };
    assert_eq!(restore.fallback_candidate(), None);
    let aborted = PostRunError::Aborted {
        reason: "stop".into(),
        detail: None,
    };
    assert_eq!(aborted.fallback_candidate(), None);
    assert_eq!(
        PostRunError::AbortCheck("io".into()).fallback_candidate(),
        None
    );
}

fn merge_with_abort_after_successful_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let result = abort_result_path(&tmp);
    let work = tempfile::tempdir().unwrap();
    let empty = malvin::test_support::test_utils::empty_session_dotfile_backups(work.path());
    let err = merge_agent_with_workspace_session_restore_and_check_abort(
        Ok(()),
        work.path(),
        &empty,
        &result,
    )
    .unwrap_err();
    assert_eq!(
        err,
        PostRunError::Aborted {
            reason: "stop".into(),
            detail: None
        }
    );
    assert_eq!(err.to_string(), "ABORT: stop");
}

fn merge_with_abort_does_not_claim_restore_failed_when_restore_succeeded() {
    let tmp = tempfile::tempdir().unwrap();
    let result = abort_result_path(&tmp);
    let work = tempfile::tempdir().unwrap();
    let empty = malvin::test_support::test_utils::empty_session_dotfile_backups(work.path());
    let err = merge_agent_with_workspace_session_restore_and_check_abort(
        Err("wf failed".into()),
        work.path(),
        &empty,
        &result,
    )
    .unwrap_err();
    assert_eq!(
        err,
        PostRunError::Aborted {
            reason: "stop".into(),
            detail: Some(Box::new(PostRunError::Agent("wf failed".into())))
        }
    );
}

fn work_dir_with_checks(
    content: &str,
) -> (tempfile::TempDir, malvin::artifacts::SessionDotfileBackups) {
    let work = tempfile::tempdir().unwrap();
    malvin::seed_malvin_checks(work.path(), content);
    let backups = malvin::test_support::test_utils::empty_session_dotfile_backups(work.path());
    (work, backups)
}

fn merge_with_abort_combines_restore_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let result = abort_result_path(&tmp);
    let (work, backups) = work_dir_with_checks("x\n");
    malvin::seed_malvin_checks(work.path(), "changed\n");
    let err = merge_agent_with_workspace_session_restore_and_check_abort(
        Err("wf failed".into()),
        work.path(),
        &backups,
        &result,
    )
    .unwrap_err();
    let text = err.to_string();
    assert!(text.contains("ABORT: stop"), "{text}");
    assert!(text.contains("wf failed"), "{text}");
    assert_eq!(err.fallback_candidate(), None);
}

#[test]
fn kiss_bundled_cli_agent_post_run_tests() {
    merge_timing_ok_agent_ok_propagates_timing_err();
    merge_timing_ok_agent_err_drops_timing_result();
    merge_both_ok();
    prefer_primary_appends_secondary_error_when_primary_fails();
    prefer_primary_surfaces_secondary_when_primary_ok();
    prefer_primary_ok_when_both_ok();
    prefer_primary_surfaces_primary_when_secondary_ok();
    post_run_error_text_keeps_the_established_wording();
    only_agent_failures_are_fallback_candidates();
    merge_with_abort_after_successful_restore();
    merge_with_abort_does_not_claim_restore_failed_when_restore_succeeded();
    merge_with_abort_combines_restore_failure();
}
