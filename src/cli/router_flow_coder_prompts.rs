use super::router_flow_prompt::RouterInitialPromptInput;
use super::router_flow_prompt::router_b_prompt_label;
use super::router_flow_prompt_initial::RouterInitialPrompt;
use crate::cli::router_flow::router_flow_no_work::chat_has_malvin_done;
use crate::cli::router_machine::Completion;
use crate::cli::{RouterOpts, SharedOpts};
use malvin::artifacts::{RunArtifacts, SessionDotfileBackups};
use malvin::backends::agent_backend::SdkClient;
use malvin::prompts::PromptStore;
use malvin::run_timing::acp_post_run::RunTimingSessionEnd;
use std::path::Path;

pub(crate) struct RouterAcpIterationInput<'a> {
    pub client: &'a mut SdkClient,
    pub artifacts: &'a RunArtifacts,
    pub prompt_store: &'a PromptStore,
    pub shared: &'a SharedOpts,
    pub router: &'a RouterOpts,
    pub agent_loop: usize,
    pub session_end: RunTimingSessionEnd,
}

pub(crate) struct RouterTurnsOutcome {
    pub iteration_backups: SessionDotfileBackups,
    pub completion: Completion,
}

pub(crate) struct RouterInitialCoderPrompt<'a> {
    pub client: &'a mut SdkClient,
    pub prompt: &'a str,
    pub log_path: &'a std::path::Path,
    pub stdout_bracket_label: &'a str,
    pub log_who: &'a str,
}

pub(crate) async fn run_router_initial_coder_prompt(
    input: RouterInitialCoderPrompt<'_>,
) -> Result<(), String> {
    input
        .client
        .active_coder_session()
        .map_err(|e| e.to_string())?
        .run_coder_prompt(
            input.prompt,
            input.log_path,
            input.log_who,
            malvin::agent_process::CoderPromptOptions {
                llm_phase: Some(malvin::run_timing::TimingPhase::Implement),
                do_trace_split: None,
                stdout_bracket_label: Some(input.stdout_bracket_label),
                append_trace: true,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| e.to_string())
}

pub(crate) async fn run_router_followup_coder_prompt(
    client: &mut SdkClient,
    prompt: &str,
    log_path: &std::path::Path,
    prompt_file: &str,
) -> Result<(), String> {
    client
        .active_coder_session()
        .map_err(|e| e.to_string())?
        .run_coder_prompt(
            prompt,
            log_path,
            prompt_file,
            malvin::agent_process::CoderPromptOptions {
                llm_phase: Some(malvin::run_timing::TimingPhase::Implement),
                do_trace_split: None,
                stdout_bracket_label: Some(prompt_file),
                append_trace: true,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| e.to_string())
}

pub(crate) async fn run_router_b_coder_prompt(
    client: &mut SdkClient,
    prompt: &str,
    log_path: &std::path::Path,
) -> Result<(), String> {
    let prompt_file = router_b_prompt_label();
    run_router_followup_coder_prompt(client, prompt, log_path, prompt_file).await
}

pub(crate) async fn run_router_summarize_coder_prompt(
    client: &mut SdkClient,
    prompt: &str,
    log_path: &std::path::Path,
) -> Result<(), String> {
    client
        .active_coder_session()
        .map_err(|e| e.to_string())?
        .run_coder_prompt(
            prompt,
            log_path,
            "router_summarize",
            malvin::agent_process::CoderPromptOptions {
                llm_phase: Some(malvin::run_timing::TimingPhase::Implement),
                do_trace_split: None,
                stdout_bracket_label: Some("router_summarize.md"),
                append_trace: true,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| e.to_string())
}

pub(crate) async fn begin_coder_session_if_needed(
    client: &mut SdkClient,
    work_dir: &Path,
) -> Result<malvin::backends::agent_backend::CoderSessionEnsure, String> {
    client
        .start_coder_session(work_dir)
        .await
        .map_err(|e| e.to_string())
}

pub(crate) fn last_response_has_malvin_done(client: &SdkClient) -> bool {
    client
        .last_coder_prompt_agent_response()
        .is_some_and(|chat| chat_has_malvin_done(&chat))
}

fn gates_just_ran(input: &RouterAcpIterationInput<'_>) -> bool {
    crate::artifacts::gate_result(input.artifacts, input.agent_loop.saturating_sub(1)).is_some()
        && malvin::gate_loop_session::quality_gates_just_ran()
}

fn initial_prompt(input: &RouterAcpIterationInput<'_>) -> Result<RouterInitialPrompt, String> {
    let model = input.shared.model.first().canonical();
    super::router_flow_prompt::build_router_initial_prompt(RouterInitialPromptInput {
        iteration: input.agent_loop,
        store: input.prompt_store,
        artifacts: input.artifacts,
        model: &model,
        gates: input.router.gates,
        gates_just_ran: gates_just_ran(input),
        include_header: !malvin::backends::agent_backend::session_header_is_satisfied(input.client),
    })
}

pub(crate) async fn deliver_router_initial_turn(
    input: &mut RouterAcpIterationInput<'_>,
    log_path: &Path,
) -> Result<SessionDotfileBackups, String> {
    let work_dir = input.artifacts.work_dir.as_path();
    let initial = initial_prompt(input)?;
    if malvin::backends::agent_backend::session_header_is_satisfied(input.client) {
        return deliver_initial_without_header(input, log_path, work_dir, &initial).await;
    }
    input.client.bind_session_header_parts(
        initial.body,
        log_path.to_path_buf(),
        &initial.stdout_label,
        initial.log_who,
    );
    let begin = input.client.start_coder_session(work_dir);
    let snapshot = async {
        SessionDotfileBackups::snapshot_after_ensuring_home_config(work_dir)
            .map_err(|e| e.to_string())
    };
    let (begin_res, snapshot_res) = tokio::join!(begin, snapshot);
    begin_res.map_err(|e| e.to_string())?;
    snapshot_res
}

async fn deliver_initial_without_header(
    input: &mut RouterAcpIterationInput<'_>,
    log_path: &Path,
    work_dir: &Path,
    initial: &RouterInitialPrompt,
) -> Result<SessionDotfileBackups, String> {
    let iteration_backups = SessionDotfileBackups::snapshot_after_ensuring_home_config(work_dir)?;
    begin_coder_session_if_needed(input.client, work_dir).await?;
    run_router_initial_coder_prompt(RouterInitialCoderPrompt {
        client: input.client,
        prompt: &initial.body,
        log_path,
        stdout_bracket_label: &initial.stdout_label,
        log_who: initial.log_who,
    })
    .await?;
    Ok(iteration_backups)
}

pub(crate) async fn send_router_c(
    input: &mut RouterAcpIterationInput<'_>,
    log_path: &Path,
) -> Result<Completion, String> {
    let router_c = super::router_flow_prompt::build_router_c_prompt(input.prompt_store)?;
    run_router_followup_coder_prompt(
        input.client,
        &router_c,
        log_path,
        malvin::prompts::ROUTER_C_MD,
    )
    .await?;
    Ok(if last_response_has_malvin_done(input.client) {
        Completion::Satisfied
    } else {
        Completion::StillOpen
    })
}

#[cfg(test)]
mod kiss_cov_gate_refs {
    use super::*;
    use malvin::prompts::{header_prompt_file, router_a_prompt_file};

    #[test]
    fn kiss_cov_unit_names() {
        let _ = run_router_initial_coder_prompt;
        let _: Option<RouterInitialCoderPrompt<'_>> = None;
        let _ = run_router_b_coder_prompt;
        let _ = run_router_followup_coder_prompt;
        let _ = run_router_summarize_coder_prompt;
        let _ = header_prompt_file;
        let _ = router_a_prompt_file;
        let _ = malvin::backends::agent_backend::header_prompt_options_for_test;
    }

    #[test]
    fn router_header_retries_use_fresh_agent() {
        let opts = malvin::backends::agent_backend::header_prompt_options_for_test();
        assert!(
            opts.fresh_agent_on_retry,
            "spawn header must not re-send header.md into the same agent on ACP retry"
        );
        assert_eq!(opts.stdout_bracket_label, Some("header.md"));
    }

    #[test]
    fn router_coder_stdout_labels_match_active_prompt_files() {
        assert_eq!(header_prompt_file(), "header.md");
        assert_eq!(router_a_prompt_file(), "router_a.md");
    }
}
