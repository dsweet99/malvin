use std::process::Stdio;

use super::agy_cli::session::AgySession;
use crate::agent_process::AgentError;
use crate::agent_process::malvin_sandbox::SandboxSpawnTicket;
use crate::backends::bridge_sdk::{BridgeSpawnArgs, SpawnedStdio, StdioChild, StreamLog};
use crate::config::model_id::{ModelParam, ParsedModel};

const STREAM_JSON: &str = "stream-json";
const TEARDOWN_CANCEL_LINE: &str = "error: stream input cancelled: context canceled";
const FIXED_ARGS: [&str; 6] = [
    "--input-format",
    STREAM_JSON,
    "--output-format",
    STREAM_JSON,
    "--dangerously-skip-permissions",
    "--disable-slash-commands",
];

pub(crate) async fn agy_spawn_session(args: BridgeSpawnArgs<'_>) -> Result<AgySession, AgentError> {
    let mut ticket = crate::agent_process::malvin_sandbox::take_sandbox_spawn_ticket()
        .map_err(AgentError::classified)?;
    if crate::agent_process::test_no_real_agent_enabled() {
        return Err(AgentError::ordinary(
            "agy mock session is not configured for MALVIN_TEST_NO_REAL_AGENT",
        ));
    }
    let process = spawn_agy_process(&args, &mut ticket)?;
    let session = build_agy_session(&args, process, ticket)?;
    crate::backends::bridge_sdk::start_mem_watch(session.stdio.mem_watch_args());
    Ok(session)
}

fn spawn_agy_process(
    args: &BridgeSpawnArgs<'_>,
    ticket: &mut SandboxSpawnTicket,
) -> Result<SpawnedStdio, AgentError> {
    let bin = super::agy_cli::discover::resolve_agy_bin().map_err(AgentError::classified)?;
    let mut cmd = crate::agent_process::agent_scope::malvin_agent_tokio_command(bin, ticket);
    cmd.args(agy_args(args.model))
        .current_dir(args.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| AgentError::ordinary(format!("spawn agy: {e}")))?;
    let (stdin, stdout) = crate::backends::bridge_sdk::take_stdio_forward_stderr_filtered(
        &mut child,
        "agy",
        is_teardown_cancel_line,
    )?;
    Ok(SpawnedStdio::new(child, stdin, stdout))
}

pub(crate) fn is_teardown_cancel_line(line: &str) -> bool {
    line.trim() == TEARDOWN_CANCEL_LINE
}

pub(crate) fn agy_args(model: &ParsedModel) -> Vec<String> {
    let mut argv: Vec<String> = FIXED_ARGS.iter().map(ToString::to_string).collect();
    argv.extend(["--model".to_string(), model.slug.clone()]);
    for param in &model.params {
        if let ModelParam::Effort(level) = param {
            argv.extend(["--effort".to_string(), level.name().to_string()]);
        }
    }
    argv
}

fn build_agy_session(
    args: &BridgeSpawnArgs<'_>,
    mut process: SpawnedStdio,
    ticket: SandboxSpawnTicket,
) -> Result<AgySession, AgentError> {
    process
        .baseline_pids
        .extend(crate::agent_process::malvin_sandbox::malvin_spawn_baseline());
    crate::agent_process::malvin_sandbox::note_active_sandbox_session(
        ticket,
        process.pgid,
        process.baseline_pids.clone(),
        args.cwd,
    )
    .map_err(AgentError::classified)?;
    Ok(AgySession {
        stdio: StdioChild::new(process, args.cwd.to_path_buf(), StreamLog::from_spawn(args)),
        usage_total: std::sync::Mutex::new(None),
    })
}
