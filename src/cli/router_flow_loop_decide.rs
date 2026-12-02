use crate::cli::repo_checks::GateRunError;
use crate::cli::router_flow::router_flow_acp::RouterExitSummarize;
use crate::cli::router_machine::trace_router_transition;
use crate::cli::router_machine::{
    Completion, Effect, Iteration, RouterEvent, RouterState, RunOutcome, transition,
};
use crate::cli::workflow_router_shared::run_router_workspace_gates;
use malvin::artifacts::{RunArtifacts, SessionDotfileBackups};

pub(crate) enum RouterLoopDecision {
    Continue,
    Exit,
    ExitGatesFailed(GateRunError),
}

pub(crate) struct RouterLoopPolicy {
    pub decision: RouterLoopDecision,
    pub state: RouterState,
}

pub(crate) struct RouterLoopExitInput<'a> {
    pub artifacts: &'a RunArtifacts,
    pub backups: &'a SessionDotfileBackups,
    pub completion: Completion,
    pub gates: bool,
    pub agent_loop: usize,
    pub max_loops: usize,
}

pub(crate) fn decide_router_loop_exit(input: RouterLoopExitInput<'_>) -> RouterLoopPolicy {
    if matches!(input.completion, Completion::Impasse) {
        malvin::herdr::notify_working();
    }
    let iteration = Iteration::new(input.agent_loop, input.max_loops)
        .expect("router loop bounds are validated before iteration");
    let state = RouterState::Restoring {
        iteration,
        completion: input.completion,
    };
    let policy = transition(
        state.clone(),
        RouterEvent::FilesRestored {
            gates_enabled: input.gates,
        },
    )
    .expect("files restored is valid after a router iteration");
    trace_router_transition(input.artifacts, &state, &policy.next);
    match policy.effect {
        Some(Effect::RunGates) => {
            decide_router_gates_exit(input.artifacts, input.backups, iteration)
        }
        Some(Effect::CloseSession) => RouterLoopPolicy {
            decision: RouterLoopDecision::Continue,
            state: policy.next,
        },
        Some(Effect::SendSummary) => RouterLoopPolicy {
            decision: RouterLoopDecision::Exit,
            state: policy.next,
        },
        effect => panic!("unexpected router policy effect after restore: {effect:?}"),
    }
}

pub(crate) fn decide_router_gates_exit(
    artifacts: &RunArtifacts,
    backups: &SessionDotfileBackups,
    iteration: Iteration,
) -> RouterLoopPolicy {
    malvin::gate_loop_session::set_active_gate_iteration(Some(iteration.current()));
    let gate_result = run_router_workspace_gates(artifacts, backups, true);
    malvin::gate_loop_session::set_active_gate_iteration(None);
    if let Err(err) =
        crate::artifacts::record_gate_result(artifacts, iteration.current(), gate_result.is_ok())
    {
        malvin::output::print_log_warning(&format!(
            "Could not record gate result for iteration {}: {err}",
            iteration.current()
        ));
    }
    let event = if gate_result.is_ok() {
        RouterEvent::GatesPassed
    } else {
        RouterEvent::GatesFailed
    };
    let state = RouterState::AwaitingGates(iteration);
    let policy = transition(state.clone(), event).expect("gate results are valid after RunGates");
    trace_router_transition(artifacts, &state, &policy.next);
    let decision = match (&policy.next, gate_result) {
        (
            RouterState::Summarizing {
                outcome: RunOutcome::GatesFailed,
            },
            Err(detail),
        ) => RouterLoopDecision::ExitGatesFailed(detail),
        (RouterState::Summarizing { .. }, _) => RouterLoopDecision::Exit,
        (RouterState::ClosingThenStart(_), _) => RouterLoopDecision::Continue,
        (next, _) => panic!("unexpected router state after gates: {next:?}"),
    };
    RouterLoopPolicy {
        decision,
        state: policy.next,
    }
}

pub(crate) fn prefer_exit_gates_over_acp(
    last_acp: &Result<(), String>,
    decision: RouterLoopDecision,
) -> RouterLoopDecision {
    match decision {
        RouterLoopDecision::ExitGatesFailed(detail) => RouterLoopDecision::ExitGatesFailed(detail),
        _ if last_acp.is_err() => RouterLoopDecision::Exit,
        RouterLoopDecision::Continue => RouterLoopDecision::Continue,
        RouterLoopDecision::Exit => RouterLoopDecision::Exit,
    }
}

pub(crate) const fn router_exit_summarize_for(
    decision: &RouterLoopDecision,
) -> RouterExitSummarize {
    match decision {
        RouterLoopDecision::Continue => RouterExitSummarize::Skip,
        RouterLoopDecision::Exit | RouterLoopDecision::ExitGatesFailed(_) => {
            RouterExitSummarize::Run
        }
    }
}
