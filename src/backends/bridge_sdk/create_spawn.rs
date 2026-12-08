use std::collections::HashSet;
use std::process::Stdio;

use crate::agent_process::AgentError;
use crate::agent_process::malvin_sandbox::{
    SandboxSpawnTicket, malvin_spawn_baseline, note_active_sandbox_session,
    take_sandbox_spawn_ticket,
};

use super::bridge_sdk::{
    BridgeSession, BridgeSpawnArgs, CreateArgs, SpawnedStdio, StdioChild, StreamLog, send_create,
    start_mem_watch,
};

pub(crate) type BridgeCommandBuilder<'a> =
    &'a (dyn Fn(&mut SandboxSpawnTicket) -> Result<tokio::process::Command, AgentError> + Sync);

pub(crate) async fn spawn_create_bridge(
    args: BridgeSpawnArgs<'_>,
    label: &str,
    build: BridgeCommandBuilder<'_>,
) -> Result<BridgeSession, AgentError> {
    let mut ticket = take_sandbox_spawn_ticket().map_err(AgentError::classified)?;
    let mut command = build(&mut ticket)?;
    command
        .current_dir(args.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = command
        .spawn()
        .map_err(|error| AgentError::ordinary(format!("spawn {label}: {error}")))?;
    let session = open_session(&args, child, ticket, label)?;
    start_mem_watch(session.stdio.mem_watch_args());
    send_create(
        &session,
        CreateArgs {
            cwd: args.cwd,
            model: &args.wire_model(),
            api_key: None,
            models_json_path: None,
        },
    )
    .await?;
    Ok(session)
}

fn open_session(
    args: &BridgeSpawnArgs<'_>,
    mut child: tokio::process::Child,
    ticket: SandboxSpawnTicket,
    label: &str,
) -> Result<BridgeSession, AgentError> {
    let (stdin, stdout, stderr) = take_stdio(&mut child, label)?;
    crate::backends::cursor_sdk::bridge_stderr::start_filtered_forward(stderr);
    let pgid = child.id();
    let baseline = malvin_spawn_baseline();
    register_sandbox(ticket, pgid, &baseline, args.cwd)?;
    Ok(BridgeSession {
        stdio: StdioChild::new(
            SpawnedStdio {
                child,
                stdin,
                stdout,
                pgid,
                baseline_pids: baseline,
            },
            args.cwd.to_path_buf(),
            StreamLog::from_spawn(args),
        ),
        agent_id: std::sync::Mutex::new(None),
    })
}

fn take_stdio(
    child: &mut tokio::process::Child,
    label: &str,
) -> Result<
    (
        tokio::process::ChildStdin,
        tokio::process::ChildStdout,
        tokio::process::ChildStderr,
    ),
    AgentError,
> {
    let missing = |stream: &str| AgentError::ordinary(format!("{label} {stream} missing"));
    let stdin = child.stdin.take().ok_or_else(|| missing("stdin"))?;
    let stdout = child.stdout.take().ok_or_else(|| missing("stdout"))?;
    let stderr = child.stderr.take().ok_or_else(|| missing("stderr"))?;
    Ok((stdin, stdout, stderr))
}

fn register_sandbox(
    ticket: SandboxSpawnTicket,
    pgid: Option<u32>,
    baseline: &HashSet<u32>,
    cwd: &std::path::Path,
) -> Result<(), AgentError> {
    note_active_sandbox_session(ticket, pgid, baseline.clone(), cwd).map_err(AgentError::classified)
}
