use crate::agent_process::AgentError;
use crate::agent_process::malvin_sandbox::SandboxSpawnTicket;
use crate::backends::bridge_sdk::{BridgeSession, BridgeSpawnArgs, spawn_create_bridge};
use crate::config::thinking_level::ThinkingLevel;

use super::agy_sdk::bridge_install::{BRIDGE_SCRIPT, ensure_installed};

pub(crate) const THINKING_ENV: &str = "MALVIN_AGY_THINKING";
const UNBUFFERED_ENV: &str = "PYTHONUNBUFFERED";

pub(crate) async fn agy_spawn_bridge(
    args: BridgeSpawnArgs<'_>,
) -> Result<BridgeSession, AgentError> {
    let thinking = args.thinking;
    let build = move |ticket: &mut SandboxSpawnTicket| bridge_command(thinking, ticket);
    spawn_create_bridge(args, "agy-sdk-bridge", &build).await
}

fn bridge_command(
    thinking: Option<ThinkingLevel>,
    ticket: &mut SandboxSpawnTicket,
) -> Result<tokio::process::Command, AgentError> {
    let bridge = ensure_installed().map_err(AgentError)?;
    let mut command =
        crate::agent_process::agent_scope::malvin_agent_tokio_command(bridge.python.clone(), ticket);
    command.arg(bridge.script(BRIDGE_SCRIPT));
    apply_thinking_env(command.as_std_mut(), thinking);
    Ok(command)
}

fn apply_thinking_env(command: &mut std::process::Command, thinking: Option<ThinkingLevel>) {
    command.env(UNBUFFERED_ENV, "1").env_remove(THINKING_ENV);
    if let Some(level) = thinking {
        command.env(THINKING_ENV, level.name());
    }
}

#[cfg(test)]
mod tests {
    use super::{THINKING_ENV, apply_thinking_env};
    use crate::config::thinking_level::ThinkingLevel;

    fn env_of(command: &std::process::Command, key: &str) -> Option<Option<String>> {
        command
            .get_envs()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn thinking_env_is_set_only_from_the_model_param() {
        let mut bare = std::process::Command::new("true");
        apply_thinking_env(&mut bare, None);
        assert_eq!(env_of(&bare, THINKING_ENV), Some(None));

        let mut high = std::process::Command::new("true");
        apply_thinking_env(&mut high, Some(ThinkingLevel::Xhigh));
        assert_eq!(env_of(&high, THINKING_ENV), Some(Some("xhigh".into())));
    }
}
