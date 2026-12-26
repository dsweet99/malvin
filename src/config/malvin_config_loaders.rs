use std::collections::BTreeMap;

use crate::config::log_gc_config::LogsGcConfig;
use crate::config::model_id::ParsedModel;

use super::malvin_config_file::load_malvin_config;

use crate::byte_size::GIB;

pub fn load_logs_gc_config() -> LogsGcConfig {
    load_malvin_config().logs
}

#[must_use]
pub fn load_mem_limit_bytes() -> u64 {
    let gb = load_mem_limit_gb();
    gb.saturating_mul(GIB)
}

#[must_use]
pub fn load_mem_limit_gb() -> u64 {
    use crate::sync_recover::MutexExt;
    static FIXED_PER_CONFIG: std::sync::Mutex<BTreeMap<std::path::PathBuf, u64>> =
        std::sync::Mutex::new(BTreeMap::new());
    let path = crate::workspace::workspace_paths::malvin_home_config_path();
    *FIXED_PER_CONFIG
        .lock_recover()
        .entry(path)
        .or_insert_with(|| load_malvin_config().mem_limit_gb)
}

#[must_use]
pub fn tool_io_enabled() -> bool {
    load_malvin_config().tool_io
}

#[must_use]
pub fn facts_enabled() -> bool {
    load_malvin_config().experimental.facts
}

pub fn parse_model_cli_arg(raw: &str) -> Result<ParsedModel, String> {
    load_malvin_config().resolve_model(raw)
}

fn home_aliases() -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let cfg = load_malvin_config();
    (cfg.model_aliases, cfg.remote_aliases)
}

#[must_use]
pub(crate) fn load_model_aliases() -> BTreeMap<String, String> {
    home_aliases().0
}

#[must_use]
pub fn load_remote_aliases() -> BTreeMap<String, String> {
    home_aliases().1
}

pub fn parse_model_list_cli_arg(raw: &str) -> Result<crate::config::model_list::ModelList, String> {
    let config = load_malvin_config();
    let models = crate::config::model_list::split_model_list(raw)?
        .into_iter()
        .map(|model| config.resolve_model(model))
        .collect::<Result<Vec<_>, _>>()?;
    crate::config::model_list::ModelList::new(models)
}
