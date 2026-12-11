use crate::cli::router_flow::router_flow_prompt;
use crate::cli::router_machine::{Completion, RouterState, after_session_closed, after_summary};
use malvin::artifacts::SessionDotfileBackups;
use malvin::backends::agent_backend::{SdkClient, set_implement_display_name};
use malvin::run_timing::agent_post_run::RunTimingSessionEnd;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub(crate) use super::router_flow_agent_support;

pub(crate) use super::router_flow_coder_prompts;

pub(crate) use super::router_flow_summary_line;

pub(crate) use router_flow_agent_support::{
    RouterAgentIterationInput, RouterExitSummarize, router_iteration_log_path,
};

use router_flow_agent_support::{run_router_turns, snapshot_iteration_backups};
use router_flow_coder_prompts::run_router_summarize_coder_prompt;
use router_flow_summary_line::emit_router_summary_line;

pub(crate) enum RouterAgentIterationOutcome {
    Closed {
        agent_result: Result<(), String>,
        timing: Arc<Mutex<malvin::run_timing::RunTiming>>,
        iteration_backups: SessionDotfileBackups,
    },
    Open {
        iteration_backups: SessionDotfileBackups,
        completion: Completion,
        timing: Arc<Mutex<malvin::run_timing::RunTiming>>,
    },
}

pub(crate) type SessionEndParts<'a> = (
    &'a mut SdkClient,
    &'a Path,
    &'a Arc<Mutex<malvin::run_timing::RunTiming>>,
    RunTimingSessionEnd,
);

pub(crate) async fn run_router_agent_open_iteration(
    mut input: RouterAgentIterationInput<'_>,
) -> RouterAgentIterationOutcome {
    let work_dir = input.artifacts.work_dir.as_path();
    let log_path = router_iteration_log_path(input.artifacts, input.agent_loop);
    let timing = input.client.attach_run_timing_for_session();
    malvin::run_timing::set_run_timing_json_dir(&timing, &input.artifacts.run_dir);
    set_implement_display_name(input.client, "router");
    let session_end = input.session_end;
    let run_dir = input.artifacts.run_dir.clone();
    match run_router_turns(&mut input, log_path.as_path()).await {
        Ok(turns) => RouterAgentIterationOutcome::Open {
            iteration_backups: turns.iteration_backups,
            completion: turns.completion,
            timing,
        },
        Err(e) => {
            let parts: SessionEndParts<'_> = (input.client, &run_dir, &timing, session_end);
            RouterAgentIterationOutcome::Closed {
                agent_result: abort_router_agent_session(parts, e).await,
                timing,
                iteration_backups: snapshot_iteration_backups(work_dir),
            }
        }
    }
}

pub(crate) async fn finalize_router_agent_iteration(
    input: &mut RouterAgentIterationInput<'_>,
    timing: Arc<Mutex<malvin::run_timing::RunTiming>>,
    exit_summarize: RouterExitSummarize,
    phase: RouterState,
) -> Result<(), String> {
    let log_path = router_iteration_log_path(input.artifacts, input.agent_loop);
    let summary_result = match exit_summarize {
        RouterExitSummarize::Run => {
            run_exit_summarize_then_log_summary(input, log_path.as_path()).await
        }
        RouterExitSummarize::Skip => Ok(()),
    };
    let phase = summary_phase(input, exit_summarize, phase, summary_result.is_ok());
    let run_dir = input.artifacts.run_dir.clone();
    let parts: SessionEndParts<'_> = (input.client, run_dir.as_path(), &timing, input.session_end);
    let closed = match exit_summarize {
        RouterExitSummarize::Run => end_router_agent_session(parts, summary_result).await,
        RouterExitSummarize::Skip => emit_router_agent_timing(parts, summary_result),
    };
    let _finished = after_session_closed(input.artifacts, phase, closed.is_ok());
    closed
}

fn summary_phase(
    input: &RouterAgentIterationInput<'_>,
    exit_summarize: RouterExitSummarize,
    phase: RouterState,
    summary_ok: bool,
) -> RouterState {
    match exit_summarize {
        RouterExitSummarize::Run => after_summary(input.artifacts, phase, summary_ok),
        RouterExitSummarize::Skip => phase,
    }
}

async fn run_exit_summarize_then_log_summary(
    input: &mut RouterAgentIterationInput<'_>,
    log_path: &Path,
) -> Result<(), String> {
    let model = input.shared.model.first().canonical();
    let body = router_flow_prompt::build_router_summarize_prompt(
        router_flow_prompt::RouterSummarizePromptInput {
            store: input.prompt_store,
            artifacts: input.artifacts,
            model: &model,
        },
    )?;
    run_router_summarize_coder_prompt(input.client, &body, log_path).await?;
    emit_router_summary_line(input.artifacts, input.agent_loop)
}

pub(crate) fn emit_router_agent_timing(
    parts: SessionEndParts<'_>,
    agent_result: Result<(), String>,
) -> Result<(), String> {
    let (client, run_dir, timing, session_end) = parts;
    malvin::agent_post_run::emit_run_timing_after_backend(
        malvin::agent_post_run::RunTimingAfterBackend {
            backend: client,
            run_dir,
            timing,
            agent_result,
            session_end,
        },
    )
}

pub(crate) async fn end_router_agent_session(
    parts: SessionEndParts<'_>,
    run_res: Result<(), String>,
) -> Result<(), String> {
    let end_res = parts.0.end_coder_session().await.map_err(|e| e.to_string());
    let merged = malvin::agent_post_run::prefer_primary_over_secondary(
        run_res,
        end_res,
        "end coder session",
    );
    emit_router_agent_timing(parts, merged)
}

pub(crate) async fn abort_router_agent_session(
    parts: SessionEndParts<'_>,
    err: String,
) -> Result<(), String> {
    malvin::output::print_log_error(&err);
    crate::cli::error_run_log::note_command_error_emitted(&err);
    crate::cli::error_run_log::append_command_error_to_run_log(&err);
    parts.0.set_run_timing(None);
    end_router_agent_session(parts, Err(err)).await
}
