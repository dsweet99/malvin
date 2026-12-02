use malvin::artifacts::{RunArtifacts, SessionDotfileBackups, ensure_gate_exp_log_file};
use malvin::slow_task_watch::WatchedPromptFlag;
use std::path::Path;

pub(crate) use super::router_flow_coder_prompts::{RouterAcpIterationInput, RouterTurnsOutcome};
use super::router_flow_fact_agent::{FactAgentSpec, start_fact_agent_watch_if_enabled};

#[cfg(test)]
pub(crate) use super::router_flow_coder_prompts::{deliver_router_initial_turn, send_router_c};

#[path = "router_flow_turn_policy.rs"]
mod turn_policy;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RouterExitSummarize {
    Run,
    Skip,
}

pub(crate) fn router_iteration_log_path(
    artifacts: &RunArtifacts,
    agent_loop: usize,
) -> std::path::PathBuf {
    artifacts.log_path(&format!("router_{agent_loop}"))
}

pub(crate) const fn empty_iteration_backups() -> SessionDotfileBackups {
    SessionDotfileBackups::all_missing()
}

pub(crate) fn snapshot_iteration_backups(work_dir: &Path) -> SessionDotfileBackups {
    SessionDotfileBackups::snapshot_after_ensuring_home_config(work_dir)
        .unwrap_or_else(|_| empty_iteration_backups())
}

pub(crate) async fn run_router_turns(
    input: &mut RouterAcpIterationInput<'_>,
    log_path: &Path,
) -> Result<RouterTurnsOutcome, String> {
    let _exp_log =
        ensure_gate_exp_log_file(input.artifacts, input.agent_loop).map_err(|e| e.to_string())?;
    input
        .client
        .force_fresh_coder_agent()
        .await
        .map_err(|e| e.to_string())?;
    let flag = WatchedPromptFlag::default();
    let _fact_watch = start_fact_agent_watch_if_enabled(
        &FactAgentSpec {
            store: input.prompt_store,
            artifacts: input.artifacts,
            models: &input.shared.model,
        },
        &flag,
        malvin::config::malvin_config_file::facts_enabled(),
    );
    turn_policy::follow_prompt_effects(input, log_path, &flag).await
}

#[cfg(test)]
#[path = "router_flow_acp_support_tests.rs"]
mod router_flow_acp_support_tests;

#[cfg(test)]
#[path = "router_flow_acp_support_kiss_cov_tests.rs"]
mod router_flow_acp_support_kiss_cov_tests;

#[cfg(test)]
#[path = "router_flow_acp_support_done_tests.rs"]
mod router_flow_acp_support_done_tests;

#[cfg(test)]
#[path = "router_flow_acp_support_fresh_agent_tests.rs"]
mod router_flow_acp_support_fresh_agent_tests;
