use std::collections::BTreeMap;

use super::AgentConfig;

pub(crate) fn parse_agent_config(
    text: impl crate::config::config_toml::ConfigToml,
    model_aliases: &BTreeMap<String, String>,
) -> Result<AgentConfig, String> {
    let value = text.toml()?;
    let agent = value
        .get("agent")
        .ok_or_else(|| "missing [agent] section".to_string())?;
    agent_config_from_table(agent, model_aliases)
}

pub(crate) fn agent_config_from_table(
    agent: &toml::Value,
    model_aliases: &BTreeMap<String, String>,
) -> Result<AgentConfig, String> {
    let defaults = AgentConfig::default();
    agent_config_base(agent, &defaults, model_aliases)
}

fn agent_config_base(
    agent: &toml::Value,
    defaults: &AgentConfig,
    model_aliases: &BTreeMap<String, String>,
) -> Result<AgentConfig, String> {
    let model = parse_config_models(agent.get("model"), &defaults.model, model_aliases, "model")?;
    Ok(AgentConfig {
        model,
        model_lite: agent
            .get("model_lite")
            .map(|value| {
                parse_config_models(Some(value), &defaults.model, model_aliases, "model_lite")
            })
            .transpose()?,
        max_backend_retries: read_backend_retries(agent).unwrap_or(defaults.max_backend_retries),
    })
}

fn parse_config_models(
    value: Option<&toml::Value>,
    defaults: &crate::config::model_list::ModelList,
    aliases: &BTreeMap<String, String>,
    key: &str,
) -> Result<crate::config::model_list::ModelList, String> {
    let Some(value) = value else {
        return Ok(defaults.clone());
    };
    let entries = match value {
        toml::Value::Array(entries) => entries.iter().collect(),
        toml::Value::String(_) => vec![value],
        _ => return Err(format!("[agent].{key} must be a list of model strings")),
    };
    let models = entries
        .into_iter()
        .map(|entry| {
            let raw = entry
                .as_str()
                .ok_or_else(|| format!("[agent].{key} entries must be strings"))?
                .trim();
            if raw.is_empty() {
                return Err("model must not be empty".into());
            }
            let expanded = aliases.get(raw).map_or(raw, String::as_str);
            crate::config::model_id::require_config_model(expanded)
        })
        .collect::<Result<Vec<_>, _>>()?;
    crate::config::model_list::ModelList::new(models)
}

const LEGACY_RETRIES_KEY: &str = "max_acp_retries";
const RETRIES_EXPECTED: &str = "max_backend_retries must be a positive whole number";

fn read_backend_retries(agent: &toml::Value) -> Option<std::num::NonZeroU32> {
    let (key, value) = match (
        agent.get("max_backend_retries"),
        agent.get(LEGACY_RETRIES_KEY),
    ) {
        (Some(value), _) => ("max_backend_retries", value),
        (None, Some(value)) => {
            super::warn_config_once(
                "[agent].max_acp_retries is the old name of [agent].max_backend_retries; rename it",
            );
            (LEGACY_RETRIES_KEY, value)
        }
        (None, None) => return None,
    };
    let label = format!("[agent].{key}");
    let n: u32 = super::read_whole_number_or_warn(Some(value), &label, RETRIES_EXPECTED)?;
    std::num::NonZeroU32::new(n).or_else(|| {
        super::warn_config_once(&format!(
            "could not parse {label}: {RETRIES_EXPECTED} (got 0)"
        ));
        None
    })
}
