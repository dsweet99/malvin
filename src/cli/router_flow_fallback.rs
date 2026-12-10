use super::router_flow_loop::{RouterAgentLoopInput, run_router_agent_loops};
use crate::artifacts::AgentDirs;
use crate::cli::{CliError, SharedOpts};
use malvin::backends::agent_backend::{SdkClient, build_agent_backend};
use malvin::model_fallback::ModelFallback;
use malvin::run_timing::RunTiming;
use std::sync::{Arc, Mutex};

pub(super) fn new_router_client(shared: &SharedOpts) -> SdkClient {
    build_agent_backend(
        shared.model.first().clone(),
        shared.max_backend_retries,
        shared.agent_stdout_markdown_enabled(),
    )
}

enum RouterModelError {
    Model(String),
    Workflow(CliError),
}

pub(super) async fn run_router_models(input: RouterAgentLoopInput<'_>) -> Result<(), CliError> {
    let mut prior_timing = None;
    let mut fallback = ModelFallback::start(&input.shared.model)?;
    loop {
        let mut shared = input.shared.clone();
        shared.model = fallback.current().clone().into();
        let result = run_selected_model(
            &mut RouterAgentLoopInput {
                client: input.client,
                artifacts: input.artifacts,
                prompt_store: input.prompt_store,
                shared: &shared,
                router: input.router,
                max_loops: input.max_loops,
            },
            &mut prior_timing,
        )
        .await;
        match result {
            Ok(()) => return Ok(()),
            Err(RouterModelError::Workflow(error)) => return Err(error),
            Err(RouterModelError::Model(error)) => fallback.after_failure(error)?,
        }
    }
}

async fn run_selected_model(
    input: &mut RouterAgentLoopInput<'_>,
    prior_timing: &mut Option<Arc<Mutex<RunTiming>>>,
) -> Result<(), RouterModelError> {
    *input.client = new_router_client(input.shared);
    input.client.set_run_timing(prior_timing.clone());
    input.client.prompts_log_run_dir = Some(input.artifacts.run_dir.clone());
    input.client.trace_path = Some(AgentDirs(&input.artifacts).trace());
    input
        .client
        .ensure_authenticated()
        .map_err(|e| RouterModelError::Model(e.to_string()))?;
    let outcome = run_router_agent_loops(RouterAgentLoopInput {
        client: input.client,
        artifacts: input.artifacts,
        prompt_store: input.prompt_store,
        shared: input.shared,
        router: input.router,
        max_loops: input.max_loops,
    })
    .await
    .map_err(RouterModelError::Workflow)?;
    *prior_timing = outcome.timing;
    malvin::agent_post_run::merge_agent_restore_and_check_abort(
        outcome.last_agent,
        input.artifacts,
        &outcome.last_backups,
    )
    .map_err(|error| match error {
        malvin::agent_post_run::PostRunError::Agent(agent) => RouterModelError::Model(agent),
        other => RouterModelError::Workflow(other.to_string().into()),
    })
}

#[cfg(test)]
#[path = "router_flow_fallback_tests.rs"]
mod tests;
