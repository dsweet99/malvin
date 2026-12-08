use std::path::Path;

use malvin::artifacts::{RunArtifacts, SessionDotfileBackups};
use malvin::nested_budget_scopes::BudgetScopeLayer;

use crate::cli::repo_checks::{GateRunError, RepoGateOutput, run_repo_workspace_gates};

#[must_use]
pub(crate) fn effective_max_loops(max_loops: usize) -> usize {
    BudgetScopeLayer::effective_outer_loop_iterations(max_loops)
}

#[cfg(test)]
pub(crate) fn prefer_gate_outcome_over_summarize<T>(
    gate: Result<T, String>,
    summarize: Result<(), String>,
) -> Result<T, String> {
    match gate {
        Err(e) => Err(e),
        Ok(v) => summarize.map(|()| v),
    }
}

pub(crate) fn clear_quality_gates_log_for_next_agent(
    artifacts: &RunArtifacts,
) -> Result<(), String> {
    malvin::gate_loop_session::set_quality_gates_just_ran(false);
    malvin::artifacts::ensure_quality_gates_log_file(artifacts).map_err(|e| e.to_string())
}

fn restore_session_dotfiles_for_gates(
    work_dir: &Path,
    session_dotfile_backups: &SessionDotfileBackups,
    restore_malvin_checks: bool,
) -> Result<(), String> {
    if restore_malvin_checks {
        session_dotfile_backups.restore(work_dir)
    } else {
        session_dotfile_backups.restore_excluding_malvin_checks(work_dir)
    }
}

pub(crate) fn run_router_workspace_gates(
    artifacts: &RunArtifacts,
    session_dotfile_backups: &SessionDotfileBackups,
    restore_malvin_checks: bool,
) -> Result<(), GateRunError> {
    malvin::gate_loop_session::set_quality_gates_just_ran(false);
    let work_dir = artifacts.work_dir.as_path();
    restore_session_dotfiles_for_gates(work_dir, session_dotfile_backups, restore_malvin_checks)?;
    malvin::session_dotfile_backup::repair_invalid_malvin_home_config_on_disk()?;
    clear_quality_gates_log_for_next_agent(artifacts)?;
    let gate_result = run_repo_workspace_gates(
        work_dir,
        RepoGateOutput::Tagged,
        Some(artifacts.run_dir.as_path()),
    );
    malvin::gate_loop_session::set_quality_gates_just_ran(
        gate_result
            .as_ref()
            .map_or_else(GateRunError::is_command_failure, |()| true),
    );
    let restore_result =
        restore_dotfiles_after_gates(work_dir, session_dotfile_backups, restore_malvin_checks);
    prefer_gate_outcome_over_post_gate_cleanup(gate_result, restore_result)
}

fn restore_dotfiles_after_gates(
    work_dir: &Path,
    pre_gate: &SessionDotfileBackups,
    restore_malvin_checks: bool,
) -> Result<(), String> {
    let post_gate = SessionDotfileBackups::snapshot(work_dir).unwrap_or_else(|_| pre_gate.clone());
    let merged = malvin::session_dotfile_backup::merge_for_gate_restore(pre_gate, &post_gate);
    restore_session_dotfiles_for_gates(work_dir, &merged, restore_malvin_checks)
}

pub(crate) fn prefer_gate_outcome_over_post_gate_cleanup(
    gate_result: Result<(), GateRunError>,
    restore_result: Result<(), String>,
) -> Result<(), GateRunError> {
    gate_result?;
    Ok(restore_result?)
}
