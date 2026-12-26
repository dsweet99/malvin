use crate::output::print_log_warning;
use crate::workspace::workspace_paths::malvin_home_config_path;

#[path = "malvin_config_agent.rs"]
mod malvin_config_agent;
#[path = "malvin_config_model_policy.rs"]
mod malvin_config_model_policy;
#[path = "malvin_config_open.rs"]
mod malvin_config_open;
#[path = "malvin_config_parse.rs"]
mod malvin_config_parse;
#[path = "malvin_config_top.rs"]
mod malvin_config_top;
pub(crate) use super::malvin_config_io::{
    ensure_config_parent_dir, merge_missing_keys, parse_template_value, write_config_value,
};
pub(crate) use super::malvin_config_loaders::load_model_aliases;
pub use super::malvin_config_loaders::{
    facts_enabled, load_logs_gc_config, load_mem_limit_bytes, load_mem_limit_gb,
    load_remote_aliases, parse_model_cli_arg, parse_model_list_cli_arg, tool_io_enabled,
};
pub use super::malvin_config_types::{AgentConfig, MalvinConfig};
pub(crate) use super::malvin_config_values::{
    read_f64, read_string, read_u64, read_whole_number, read_whole_number_or_warn, warn_config_once,
};
pub(crate) use malvin_config_agent::parse_agent_config;
#[cfg(test)]
pub(crate) use malvin_config_model_policy::parse_remote_aliases;
pub(crate) use malvin_config_model_policy::{parse_aliases_lenient, parse_model_aliases};
use malvin_config_open::create_malvin_config_from_template;
pub use malvin_config_open::{
    ensure_malvin_config_file_if_missing, load_agent_config_lenient, load_agent_config_strict,
};
pub(crate) use malvin_config_parse::{config_from_value, parse_malvin_config};
pub use malvin_config_top::{
    DEFAULT_CONTEXT_SIZE, DEFAULT_TIME_SINCE_LAST_CALL_SECONDS, TokenCostRates,
};
pub(crate) use malvin_config_top::{
    parse_context_size, parse_model_token_cost_rates, parse_theme,
    parse_time_since_last_call_seconds, rates_key,
};

pub const DEFAULT_MAX_LOOPS: usize = 999;

pub fn ensure_malvin_config_file() -> Result<(), String> {
    let _ = open_malvin_config()?;
    Ok(())
}

pub fn load_malvin_config() -> MalvinConfig {
    let path = malvin_home_config_path();
    super::malvin_config_snapshot::cached(&path, || {
        merged_config_on_disk(&path).unwrap_or_else(|e| {
            print_log_warning(&e);
            config_from_value(&super::malvin_config_io::template_value_or_empty())
        })
    })
}

fn merged_config_on_disk(path: &std::path::Path) -> Result<MalvinConfig, String> {
    super::malvin_config_io::merged_config_value_on_disk(path)
        .map(|value| config_from_value(&value))
}

pub fn open_malvin_config() -> Result<MalvinConfig, String> {
    let path = malvin_home_config_path();
    ensure_config_parent_dir(&path)?;
    let template = parse_template_value()?;
    if path.is_file() {
        let meta = std::fs::metadata(&path).map_err(|e| format!("stat {}: {e}", path.display()))?;
        if meta.len() == 0 {
            std::fs::remove_file(&path)
                .map_err(|e| format!("remove empty {}: {e}", path.display()))?;
        }
    }
    if !path.is_file() {
        return create_malvin_config_from_template(&path, &template);
    }
    merged_config_on_disk(&path)
}

#[cfg(test)]
#[path = "malvin_config_file_tests_model_prefix.rs"]
mod malvin_config_file_tests_model_prefix;

#[cfg(test)]
#[path = "malvin_config_file_tests.rs"]
mod malvin_config_file_tests;

#[cfg(test)]
#[path = "malvin_config_file_tests_parse.rs"]
mod malvin_config_file_tests_parse;

#[cfg(test)]
#[path = "malvin_config_file_tests_aliases.rs"]
mod malvin_config_file_tests_aliases;

#[cfg(test)]
#[path = "malvin_config_file_tests_no_overwrite.rs"]
mod malvin_config_file_tests_no_overwrite;
