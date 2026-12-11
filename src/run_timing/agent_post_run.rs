use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::artifacts::{SessionDotfileBackups, restore_workspace_session_dotfiles};
use crate::run_timing::RunTiming;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunTimingSessionEnd {
    Finalize,
    AccumulateRun,
}

pub fn merge_agent_and_timing_results(
    agent_result: Result<(), String>,
    timing_result: std::io::Result<()>,
) -> Result<(), String> {
    match agent_result {
        Ok(()) => timing_result.map_err(|e| e.to_string()),
        Err(e) => {
            let _ = timing_result;
            Err(e)
        }
    }
}

pub fn prefer_primary_over_secondary(
    primary: Result<(), String>,
    secondary: Result<(), String>,
    both_errors_label: &'static str,
) -> Result<(), String> {
    match (primary, secondary) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(e), Ok(())) => Err(e),
        (Ok(()), Err(r)) => Err(r),
        (Err(e), Err(r)) => Err(format!("{e}; {both_errors_label}: {r}")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostRunError {
    Agent(String),
    RestoreFailed {
        agent: Option<String>,
        restore: String,
    },
    Aborted {
        reason: String,
        detail: Option<Box<Self>>,
    },
    AbortCheck(String),
}

impl PostRunError {
    #[must_use]
    pub fn fallback_candidate(&self) -> Option<&str> {
        match self {
            Self::Agent(error) => Some(error),
            _ => None,
        }
    }
}

impl std::fmt::Display for PostRunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Agent(error) => f.write_str(error),
            Self::RestoreFailed {
                agent: None,
                restore,
            } => f.write_str(restore),
            Self::RestoreFailed {
                agent: Some(agent),
                restore,
            } => write!(f, "{agent}; workspace session restore failed: {restore}"),
            Self::Aborted {
                reason,
                detail: None,
            } => write!(f, "ABORT: {reason}"),
            Self::Aborted {
                reason,
                detail: Some(detail),
            } => write!(f, "ABORT: {reason}; {detail}"),
            Self::AbortCheck(error) => {
                write!(f, "cannot read result file for ABORT check: {error}")
            }
        }
    }
}

impl From<PostRunError> for String {
    fn from(error: PostRunError) -> Self {
        error.to_string()
    }
}

fn merge_agent_and_restore(
    agent: Result<(), String>,
    restore: Result<(), String>,
) -> Result<(), PostRunError> {
    match (agent, restore) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(agent), Ok(())) => Err(PostRunError::Agent(agent)),
        (agent, Err(restore)) => Err(PostRunError::RestoreFailed {
            agent: agent.err(),
            restore,
        }),
    }
}

pub fn merge_agent_with_workspace_session_restore(
    primary: Result<(), String>,
    work_dir: &Path,
    session_dotfile_backups: &SessionDotfileBackups,
) -> Result<(), PostRunError> {
    let restore_res = restore_workspace_session_dotfiles(work_dir, session_dotfile_backups);
    merge_agent_and_restore(primary, restore_res)
}

pub fn merge_agent_with_custom_restore_and_check_abort(
    primary: Result<(), String>,
    restore_res: Result<(), String>,
    result_path: &Path,
) -> Result<(), PostRunError> {
    let merge_result = merge_agent_and_restore(primary, restore_res);
    match crate::orchestrator::check_abort(result_path) {
        Ok(Some(reason)) => Err(PostRunError::Aborted {
            reason,
            detail: merge_result.err().map(Box::new),
        }),
        Ok(None) => merge_result,
        Err(e) => Err(PostRunError::AbortCheck(e.to_string())),
    }
}

pub fn merge_agent_with_workspace_session_restore_and_check_abort(
    primary: Result<(), String>,
    work_dir: &Path,
    session_dotfile_backups: &SessionDotfileBackups,
    result_path: &Path,
) -> Result<(), PostRunError> {
    let restore_res = restore_workspace_session_dotfiles(work_dir, session_dotfile_backups);
    merge_agent_with_custom_restore_and_check_abort(primary, restore_res, result_path)
}

pub struct RunTimingAfterBackend<'a> {
    pub backend: &'a mut crate::backends::agent_backend::SdkClient,
    pub run_dir: &'a Path,
    pub timing: &'a Arc<Mutex<RunTiming>>,
    pub agent_result: Result<(), String>,
    pub session_end: RunTimingSessionEnd,
}

pub fn emit_run_timing_after_backend(req: RunTimingAfterBackend<'_>) -> Result<(), String> {
    let timing_result = match req.session_end {
        RunTimingSessionEnd::Finalize => {
            crate::run_timing::finalize_run_timing_json_only(req.run_dir, req.timing)
        }
        RunTimingSessionEnd::AccumulateRun => {
            crate::run_timing::persist_open_run_timing_json(req.run_dir, req.timing)
        }
    };
    if matches!(req.session_end, RunTimingSessionEnd::Finalize) {
        req.backend.set_run_timing(None);
    }
    merge_agent_and_timing_results(req.agent_result, timing_result)
}

pub fn merge_agent_restore_and_check_abort(
    primary: Result<(), String>,
    artifacts: &crate::artifacts::RunArtifacts,
    session_dotfile_backups: &SessionDotfileBackups,
) -> Result<(), PostRunError> {
    merge_agent_with_workspace_session_restore_and_check_abort(
        primary,
        &artifacts.work_dir,
        session_dotfile_backups,
        &artifacts.artifact_result_md(),
    )
}

#[cfg(test)]
mod merge_custom_restore_tests {
    use super::*;

    #[test]
    fn custom_restore_merge_prefers_primary_error() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let result = tmp.path().join("result.md");
        std::fs::write(&result, "ok\n").expect("write");
        let err = merge_agent_with_custom_restore_and_check_abort(
            Err("agent failed".to_string()),
            Ok(()),
            &result,
        )
        .expect_err("primary");
        assert_eq!(err, PostRunError::Agent("agent failed".to_string()));
    }
}
