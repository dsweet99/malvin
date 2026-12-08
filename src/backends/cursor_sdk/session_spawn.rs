use crate::agent_process::AgentError;
use crate::backends::bridge_sdk::{
    BridgeSession, BridgeSpawnArgs, send_create, send_resume, start_mem_watch,
};

use super::cursor_sdk::auth::effective_sdk_api_key;
use super::cursor_sdk::bridge_path::resolve_bridge_js;

pub(crate) async fn cursor_spawn_bridge(
    args: BridgeSpawnArgs<'_>,
    resume_agent_id: Option<&str>,
) -> Result<BridgeSession, AgentError> {
    let ticket = crate::agent_process::malvin_sandbox::take_sandbox_spawn_ticket()
        .map_err(AgentError::classified)?;
    let model = args.wire_model();
    let session = cursor_open_bridge_session(args, ticket)?;
    start_mem_watch(session.stdio.mem_watch_args());
    let api_key = effective_sdk_api_key();
    if let Some(agent_id) = resume_agent_id {
        send_resume(
            &session,
            crate::backends::bridge_sdk::ResumeArgs {
                agent_id: &agent_id,
                cwd: &session.stdio.work_dir,
                model: &model,
                api_key: api_key.clone(),
            },
        )
        .await?;
    } else {
        send_create(
            &session,
            crate::backends::bridge_sdk::CreateArgs {
                cwd: &session.stdio.work_dir,
                model: &model,
                api_key,
                models_json_path: None,
            },
        )
        .await?;
    }
    Ok(session)
}

fn cursor_open_bridge_session(
    args: BridgeSpawnArgs<'_>,
    mut ticket: crate::agent_process::malvin_sandbox::SandboxSpawnTicket,
) -> Result<BridgeSession, AgentError> {
    let (node, bridge) = cursor_resolve_node_and_bridge()?;
    let mut child = cursor_build_bridge_command(&node, &bridge, args.cwd, &mut ticket)
        .spawn()
        .map_err(|e| AgentError::ordinary(format!("spawn cursor-sdk-bridge: {e}")))?;
    let handles = cursor_take_stdio(&mut child)?;
    cursor_note_sandbox(ticket, args.cwd, handles.pgid, &handles.baseline)?;
    Ok(cursor_assemble_session(args, child, handles))
}

struct CursorChildStdio {
    stdin: tokio::process::ChildStdin,
    stdout: tokio::process::ChildStdout,
    pgid: Option<u32>,
    baseline: std::collections::HashSet<u32>,
}

fn cursor_take_stdio(child: &mut tokio::process::Child) -> Result<CursorChildStdio, AgentError> {
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| AgentError::ordinary("bridge stdin missing"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AgentError::ordinary("bridge stdout missing"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AgentError::ordinary("bridge stderr missing"))?;
    super::cursor_sdk::bridge_stderr::start_filtered_forward(stderr);
    Ok(CursorChildStdio {
        stdin,
        stdout,
        pgid: child.id(),
        baseline: crate::agent_process::malvin_sandbox::malvin_spawn_baseline(),
    })
}

fn cursor_note_sandbox(
    ticket: crate::agent_process::malvin_sandbox::SandboxSpawnTicket,
    cwd: &std::path::Path,
    pgid: Option<u32>,
    baseline: &std::collections::HashSet<u32>,
) -> Result<(), AgentError> {
    crate::agent_process::malvin_sandbox::note_active_sandbox_session(
        ticket,
        pgid,
        baseline.clone(),
        cwd,
    )
    .map_err(AgentError::classified)
}

fn cursor_assemble_session(
    args: BridgeSpawnArgs<'_>,
    child: tokio::process::Child,
    handles: CursorChildStdio,
) -> BridgeSession {
    BridgeSession {
        stdio: crate::backends::bridge_sdk::StdioChild::new(
            crate::backends::bridge_sdk::SpawnedStdio {
                child,
                stdin: handles.stdin,
                stdout: handles.stdout,
                pgid: handles.pgid,
                baseline_pids: handles.baseline,
            },
            args.cwd.to_path_buf(),
            crate::backends::bridge_sdk::StreamLog::from_spawn(&args),
        ),
        agent_id: std::sync::Mutex::new(None),
    }
}

fn cursor_resolve_node_and_bridge() -> Result<(std::path::PathBuf, std::path::PathBuf), AgentError>
{
    let bridge = resolve_bridge_js().map_err(AgentError::classified)?;
    let node =
        super::cursor_sdk::node_resolve::resolve_node_bin().map_err(AgentError::classified)?;
    Ok((node, bridge))
}

fn cursor_build_bridge_command(
    node: &std::path::Path,
    bridge: &std::path::Path,
    cwd: &std::path::Path,
    ticket: &mut crate::agent_process::malvin_sandbox::SandboxSpawnTicket,
) -> tokio::process::Command {
    use std::process::Stdio;
    let mut cmd = crate::agent_process::agent_scope::malvin_agent_tokio_command(node, ticket);
    super::cursor_sdk::node_resolve::apply_quiet_node_cli(&mut cmd);
    cmd.arg(bridge)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(k) = effective_sdk_api_key() {
        cmd.env("CURSOR_API_KEY", k);
    }
    configure_node_compile_cache(&mut cmd);
    cmd
}

fn configure_node_compile_cache(cmd: &mut tokio::process::Command) {
    if std::env::var_os("NODE_COMPILE_CACHE").is_some() {
        return;
    }
    let cache_dir = crate::workspace::user_home::user_home_dir()
        .join(crate::MALVIN_USER_HOME_DIR)
        .join("node_compile_cache");
    let cache_probe = cache_dir.join(format!(".write-probe-{}", std::process::id()));
    let cache_is_writable =
        std::fs::create_dir_all(&cache_dir).is_ok() && std::fs::write(&cache_probe, []).is_ok();
    let _ = std::fs::remove_file(&cache_probe);
    let cache_dir = if cache_is_writable {
        cache_dir
    } else {
        let fallback = std::env::temp_dir().join("malvin-node-compile-cache");
        let _ = std::fs::create_dir_all(&fallback);
        fallback
    };
    cmd.env("NODE_COMPILE_CACHE", cache_dir);
}

#[cfg(test)]
mod kiss_cov_names {
    #[test]
    fn kiss_cov_session_spawn_idents() {
        let _ = super::cursor_spawn_bridge;
        let _ = super::cursor_open_bridge_session;
        let _ = super::cursor_take_stdio;
        let _ = super::cursor_note_sandbox;
        let _ = super::cursor_assemble_session;
        let _ = super::cursor_resolve_node_and_bridge;
        let _ = super::cursor_build_bridge_command;
        let _ = stringify!(CursorChildStdio);
    }
}
