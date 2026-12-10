use super::router_flow::router_flow_agent::router_flow_agent_support::empty_iteration_backups;
use super::router_flow::router_flow_agent::{
    RouterAgentIterationInput, RouterAgentIterationOutcome, finalize_router_agent_iteration,
    run_router_agent_open_iteration,
};
use crate::cli::CliError;
use crate::cli::workflow_router_shared::effective_max_loops;
use crate::cli::{RouterOpts, SharedOpts};
use malvin::artifacts::{RunArtifacts, SessionDotfileBackups, merge_and_sanitize_for_gate_restore};
use malvin::backends::agent_backend::SdkClient;
use malvin::prompts::PromptStore;
use malvin::run_timing::RunTiming;
use malvin::run_timing::agent_post_run::RunTimingSessionEnd;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub(crate) use super::router_flow_loop_decide;
pub(crate) use router_flow_loop_decide::{
    RouterLoopDecision, RouterLoopExitInput, decide_router_loop_exit, router_exit_summarize_for,
};

pub(crate) struct RouterAgentLoopInput<'a> {
    pub client: &'a mut SdkClient,
    pub artifacts: &'a RunArtifacts,
    pub prompt_store: &'a PromptStore,
    pub shared: &'a SharedOpts,
    pub router: &'a RouterOpts,
    pub max_loops: usize,
}

pub(crate) struct RouterAgentLoopOutcome {
    pub last_agent: Result<(), String>,
    pub last_backups: SessionDotfileBackups,
    pub timing: Option<Arc<Mutex<RunTiming>>>,
}

struct RouterLoopStepResult {
    last_agent: Result<(), String>,
    last_backups: SessionDotfileBackups,
    timing: Arc<Mutex<RunTiming>>,
    outcome: RouterLoopStepOutcome,
}

enum RouterLoopStepOutcome {
    ClosedEarly,
    Decided(RouterLoopDecision),
}

pub(crate) fn restore_router_iteration_dotfiles(
    work_dir: &Path,
    iteration_anchor: &SessionDotfileBackups,
) -> Result<SessionDotfileBackups, String> {
    let progress =
        SessionDotfileBackups::snapshot(work_dir).unwrap_or_else(|_| iteration_anchor.clone());
    let merged = merge_and_sanitize_for_gate_restore(iteration_anchor, &progress, work_dir);
    merged.restore(work_dir)?;
    Ok(merged)
}

pub(crate) async fn run_router_agent_loops(
    mut input: RouterAgentLoopInput<'_>,
) -> Result<RouterAgentLoopOutcome, CliError> {
    let max_loops = effective_max_loops(input.max_loops);
    let mut last_agent = Ok(());
    let mut last_backups = empty_iteration_backups();
    let mut last_timing = None;
    for agent_loop in 1..=max_loops {
        let step = run_one_router_loop_step(&mut input, agent_loop, max_loops).await?;
        last_agent = step.last_agent;
        last_backups = step.last_backups;
        last_timing = Some(step.timing);
        let RouterLoopStepOutcome::Decided(decision) = step.outcome else {
            break;
        };
        match router_flow_loop_decide::prefer_exit_gates_over_agent(&last_agent, decision) {
            RouterLoopDecision::Continue => {}
            RouterLoopDecision::Exit => break,
            RouterLoopDecision::ExitGatesFailed(detail) => {
                return Err(CliError::from_router_gates("malvin", &detail));
            }
        }
    }
    Ok(RouterAgentLoopOutcome {
        last_agent,
        last_backups,
        timing: last_timing,
    })
}

async fn run_one_router_loop_step(
    input: &mut RouterAgentLoopInput<'_>,
    agent_loop: usize,
    max_loops: usize,
) -> Result<RouterLoopStepResult, String> {
    let session_end = if agent_loop == max_loops {
        RunTimingSessionEnd::Finalize
    } else {
        RunTimingSessionEnd::AccumulateRun
    };
    input.client.gate_iteration.set(agent_loop);
    let open = run_router_agent_open_iteration(RouterAgentIterationInput {
        client: input.client,
        artifacts: input.artifacts,
        prompt_store: input.prompt_store,
        shared: input.shared,
        router: input.router,
        agent_loop,
        session_end,
    })
    .await;
    finish_router_loop_step(input, (agent_loop, max_loops, session_end), open).await
}

async fn finish_router_loop_step(
    input: &mut RouterAgentLoopInput<'_>,
    ids: (usize, usize, RunTimingSessionEnd),
    open: RouterAgentIterationOutcome,
) -> Result<RouterLoopStepResult, String> {
    let (agent_loop, max_loops, session_end) = ids;
    let work_dir = input.artifacts.work_dir.as_path();
    let (agent_result, iteration_backups, timing, completion) = match open {
        RouterAgentIterationOutcome::Closed {
            agent_result,
            iteration_backups,
            timing,
        } => (agent_result, iteration_backups, timing, None),
        RouterAgentIterationOutcome::Open {
            iteration_backups,
            completion,
            timing,
        } => (Ok(()), iteration_backups, timing, Some(completion)),
    };
    let last_backups = restore_router_iteration_dotfiles(work_dir, &iteration_backups)?;
    let Some(completion) = completion else {
        return Ok(RouterLoopStepResult {
            last_agent: agent_result,
            last_backups,
            timing,
            outcome: RouterLoopStepOutcome::ClosedEarly,
        });
    };
    let policy = decide_router_loop_exit(RouterLoopExitInput {
        artifacts: input.artifacts,
        backups: &last_backups,
        completion,
        gates: input.router.gates,
        agent_loop,
        max_loops,
    });
    let decision = policy.decision;
    let last_agent = finalize_router_agent_iteration(
        &mut RouterAgentIterationInput {
            client: input.client,
            artifacts: input.artifacts,
            prompt_store: input.prompt_store,
            shared: input.shared,
            router: input.router,
            agent_loop,
            session_end,
        },
        Arc::clone(&timing),
        router_exit_summarize_for(&decision),
        policy.state,
    )
    .await;
    Ok(RouterLoopStepResult {
        last_agent,
        last_backups,
        timing,
        outcome: RouterLoopStepOutcome::Decided(decision),
    })
}

#[cfg(test)]
#[path = "router_flow_loop_tests.rs"]
mod router_flow_loop_tests;
