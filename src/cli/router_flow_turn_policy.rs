use std::path::Path;

use malvin::artifacts::SessionDotfileBackups;
use malvin::slow_task_watch::WatchedPromptFlag;

use crate::cli::router_flow::router_flow_prompt;
use crate::cli::router_flow_coder_prompts::{
    RouterAgentIterationInput, RouterTurnsOutcome, deliver_router_initial_turn,
    last_response_has_malvin_done, run_router_b_coder_prompt, run_router_followup_coder_prompt,
    send_router_c,
};
use crate::cli::router_machine::trace_router_transition;
use crate::cli::router_machine::{
    Completion, Effect, Iteration, RouterEvent, RouterState, transition,
};

struct PromptRequest<'a> {
    log_path: &'a Path,
    flag: &'a WatchedPromptFlag,
}

pub(super) async fn follow_prompt_effects(
    input: &mut RouterAgentIterationInput<'_>,
    log_path: &Path,
    flag: &WatchedPromptFlag,
) -> Result<RouterTurnsOutcome, String> {
    let iteration = Iteration::new(input.agent_loop, input.agent_loop)
        .expect("router prompt phase runs only for a positive iteration");
    let mut state = RouterState::Starting(iteration);
    let mut event = RouterEvent::SessionStarted;
    let mut backups = None;
    let request = PromptRequest { log_path, flag };
    loop {
        let policy = advance(input, &state, event);
        let Some(effect) = policy.effect else {
            panic!("prompt policy ended before restore: {:?}", policy.next);
        };
        if effect == Effect::RestoreSessionFiles {
            return Ok(outcome(backups, &policy.next));
        }
        state = policy.next;
        event = match perform_prompt(input, &request, effect, &mut backups).await {
            Ok(next) => next,
            Err(err) => return Err(close_failed_prompt(input, state, err)),
        };
    }
}

async fn perform_prompt(
    input: &mut RouterAgentIterationInput<'_>,
    request: &PromptRequest<'_>,
    effect: Effect,
    backups: &mut Option<SessionDotfileBackups>,
) -> Result<RouterEvent, String> {
    match effect {
        Effect::SendAudit => send_audit(input, request, backups).await,
        Effect::SendWork => send_work(input, request).await,
        Effect::SendCompletionCheck => send_completion_check(input, request.log_path).await,
        other => panic!("no prompt action for {other:?}"),
    }
}

fn advance(
    input: &RouterAgentIterationInput<'_>,
    state: &RouterState,
    event: RouterEvent,
) -> crate::cli::router_machine::Transition {
    let policy = transition(state.clone(), event).expect("prompt event matches the router policy");
    trace_router_transition(input.artifacts, state, &policy.next);
    policy
}

async fn send_audit(
    input: &mut RouterAgentIterationInput<'_>,
    request: &PromptRequest<'_>,
    backups: &mut Option<SessionDotfileBackups>,
) -> Result<RouterEvent, String> {
    request.flag.set(true);
    let initial = deliver_router_initial_turn(input, request.log_path).await;
    request.flag.set(false);
    *backups = Some(initial?);
    let router_a_2 = router_flow_prompt::build_router_a_2_prompt(input.prompt_store)?;
    run_router_followup_coder_prompt(
        input.client,
        &router_a_2,
        request.log_path,
        malvin::prompts::router_a_2_prompt_file(),
    )
    .await?;
    Ok(if last_response_has_malvin_done(input.client) {
        RouterEvent::AuditFoundImpasse
    } else {
        RouterEvent::AuditNeedsWork
    })
}

async fn send_work(
    input: &mut RouterAgentIterationInput<'_>,
    request: &PromptRequest<'_>,
) -> Result<RouterEvent, String> {
    let model = input.shared.model.first().canonical();
    let router_b =
        router_flow_prompt::build_router_b_prompt(router_flow_prompt::RouterBPromptInput {
            store: input.prompt_store,
            artifacts: input.artifacts,
            model: &model,
        })?;
    request.flag.set(true);
    let result = run_router_b_coder_prompt(input.client, &router_b, request.log_path).await;
    request.flag.set(false);
    result?;
    Ok(RouterEvent::WorkCompleted)
}

async fn send_completion_check(
    input: &mut RouterAgentIterationInput<'_>,
    log_path: &Path,
) -> Result<RouterEvent, String> {
    let satisfied = send_router_c(input, log_path).await?;
    Ok(RouterEvent::CompletionChecked {
        satisfied: matches!(satisfied, Completion::Satisfied),
    })
}

fn close_failed_prompt(
    input: &RouterAgentIterationInput<'_>,
    state: RouterState,
    err: String,
) -> String {
    let policy = advance(input, &state, RouterEvent::EffectFailed);
    assert!(
        policy.effect == Some(Effect::CloseSession),
        "a failed prompt must close the session, got {policy:?}"
    );
    err
}

fn outcome(backups: Option<SessionDotfileBackups>, state: &RouterState) -> RouterTurnsOutcome {
    RouterTurnsOutcome {
        iteration_backups: backups.expect("audit snapshots backups before restore"),
        completion: match state {
            RouterState::Restoring { completion, .. } => *completion,
            other => panic!("restore effect must enter Restoring, got {other:?}"),
        },
    }
}
