#[path = "router_machine/domain.rs"]
mod domain;
#[path = "router_machine/error.rs"]
mod error;
#[path = "router_machine/protocol.rs"]
mod protocol;
#[path = "router_machine/transition.rs"]
mod transition;
pub(crate) use domain::{Completion, InvalidIteration, Iteration, RunOutcome};
pub(crate) use error::ProtocolError;
pub(crate) use protocol::{Effect, RouterEvent, RouterState, Transition};
pub(crate) use transition::transition;

use crate::agent_process::AgentJsonlTrace;
use crate::artifacts::AgentDirs;
use malvin::artifacts::RunArtifacts;

pub(crate) fn after_summary(
    artifacts: &RunArtifacts,
    phase: RouterState,
    summary_ok: bool,
) -> RouterState {
    let event = if summary_ok {
        RouterEvent::SummarySent
    } else {
        RouterEvent::EffectFailed
    };
    step_close(artifacts, phase, event)
}

pub(crate) fn after_session_closed(
    artifacts: &RunArtifacts,
    phase: RouterState,
    close_ok: bool,
) -> RouterState {
    let event = if close_ok {
        RouterEvent::SessionClosed
    } else {
        RouterEvent::EffectFailed
    };
    let policy = transition(phase.clone(), event).expect("close follows the router policy");
    match policy.effect {
        None | Some(Effect::StartIterationSession) => {}
        other => panic!("unexpected effect after session close: {other:?}"),
    }
    trace_router_transition(artifacts, &phase, &policy.next);
    policy.next
}

fn step_close(artifacts: &RunArtifacts, phase: RouterState, event: RouterEvent) -> RouterState {
    let policy = transition(phase.clone(), event).expect("summary follows the router policy");
    assert!(
        matches!(policy.effect, Some(Effect::CloseSession)),
        "summary must close the session, got {:?}",
        policy.effect
    );
    trace_router_transition(artifacts, &phase, &policy.next);
    policy.next
}

pub(crate) fn trace_router_transition(
    artifacts: &RunArtifacts,
    from: &RouterState,
    to: &RouterState,
) {
    let trace = AgentJsonlTrace::new(AgentDirs(artifacts).trace(), "router".into());
    trace.append_line(
        "internal",
        &serde_json::json!({
            "event": "router_transition",
            "from": format!("{from:?}"),
            "to": format!("{to:?}"),
        })
        .to_string(),
    );
}
#[cfg(test)]
#[path = "router_machine/tests.rs"]
mod tests;
