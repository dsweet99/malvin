use crate::agent_process::AgentError;
use crate::agent_process::malvin_sandbox::SandboxSpawnTicket;
use crate::backends::bridge_sdk::{BridgeSession, BridgeSpawnArgs, spawn_create_bridge};

use super::claude_sdk::bridge_path::resolve_bridge_js;

pub(crate) async fn claude_spawn_bridge(
    args: BridgeSpawnArgs<'_>,
) -> Result<BridgeSession, AgentError> {
    let params = args.model.params.clone();
    let build = move |ticket: &mut SandboxSpawnTicket| bridge_command(&params, ticket);
    spawn_create_bridge(args, "claude-sdk-bridge", &build).await
}

fn bridge_command(
    params: &[crate::config::model_id::ModelParam],
    ticket: &mut SandboxSpawnTicket,
) -> Result<tokio::process::Command, AgentError> {
    let bridge = resolve_bridge_js().map_err(AgentError::classified)?;
    let node = crate::backends::cursor_sdk::node_resolve::resolve_node_bin()
        .map_err(AgentError::classified)?;
    let mut command = crate::agent_process::agent_scope::malvin_agent_tokio_command(node, ticket);
    crate::backends::cursor_sdk::node_resolve::apply_quiet_node_cli(&mut command);
    command.arg(bridge);
    apply_claude_param_env(command.as_std_mut(), params);
    Ok(command)
}

const EFFORT_ENV: &str = "MALVIN_CLAUDE_EFFORT";
const FAST_ENV: &str = "MALVIN_CLAUDE_FAST";

fn apply_claude_param_env(
    command: &mut std::process::Command,
    params: &[crate::config::model_id::ModelParam],
) {
    use crate::config::model_id::ModelParam;
    command.env_remove(EFFORT_ENV).env_remove(FAST_ENV);
    for param in params {
        match param {
            ModelParam::Effort(level) => command.env(EFFORT_ENV, level.name()),
            ModelParam::Fast(fast) => command.env(FAST_ENV, fast.to_string()),
            _ => command,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::apply_claude_param_env;
    use crate::config::model_id::parse_model_id;

    fn env_of(command: &std::process::Command, key: &str) -> Option<Option<String>> {
        command
            .get_envs()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn bridge_env_never_inherits_outer_claude_params() {
        let mut bare = std::process::Command::new("true");
        apply_claude_param_env(&mut bare, &parse_model_id("claude:opus").unwrap().params);
        assert_eq!(env_of(&bare, "MALVIN_CLAUDE_EFFORT"), Some(None));
        assert_eq!(env_of(&bare, "MALVIN_CLAUDE_FAST"), Some(None));

        let mut effort = std::process::Command::new("true");
        let model = parse_model_id("claude:opus[effort=high]").unwrap();
        apply_claude_param_env(&mut effort, &model.params);
        assert_eq!(
            env_of(&effort, "MALVIN_CLAUDE_EFFORT"),
            Some(Some("high".into()))
        );
        assert_eq!(env_of(&effort, "MALVIN_CLAUDE_FAST"), Some(None));
    }
}
