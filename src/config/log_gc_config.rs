pub use crate::config::malvin_config_file::load_logs_gc_config;

use crate::config::malvin_config_file::{read_whole_number_or_warn, warn_config_once};

const DEFAULT_MAX_COUNT: u64 = 1000;
const DEFAULT_MAX_AGE_DAYS: u64 = 90;
const DEFAULT_TRIM_AGE_DAYS: u64 = 7;
const DEFAULT_MAX_BYTES: &str = "20GiB";
const MAX_BYTES_EXPECTED: &str = "max_bytes must be a string of a whole number and a unit \
     (B, KB, MB, GB, TB, KiB, MiB, GiB, or TiB), such as \"20GiB\"";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_field_names)]
pub struct LogsGcConfig {
    pub max_count: Option<u64>,
    pub max_age_days: Option<u64>,
    pub max_bytes: Option<u64>,
    pub trim_age_days: Option<u64>,
}

impl Default for LogsGcConfig {
    fn default() -> Self {
        Self {
            max_count: Some(DEFAULT_MAX_COUNT),
            max_age_days: Some(DEFAULT_MAX_AGE_DAYS),
            max_bytes: parse_byte_size(DEFAULT_MAX_BYTES),
            trim_age_days: Some(DEFAULT_TRIM_AGE_DAYS),
        }
    }
}

pub(crate) fn parse_logs_gc_config(
    text: impl crate::config::config_toml::ConfigToml,
) -> Result<LogsGcConfig, String> {
    let value = text.toml()?;
    let logs = value
        .get("logs")
        .ok_or_else(|| "missing [logs] section".to_string())?;
    let max_count = stored_cap(read_logs_count(logs, "max_count"), DEFAULT_MAX_COUNT);
    let max_age_days = stored_cap(read_logs_count(logs, "max_age_days"), DEFAULT_MAX_AGE_DAYS);
    let max_bytes = read_logs_max_bytes(logs);
    let trim_age_days = stored_cap(
        read_logs_count(logs, "trim_age_days"),
        DEFAULT_TRIM_AGE_DAYS,
    );
    Ok(LogsGcConfig {
        max_count,
        max_age_days,
        max_bytes,
        trim_age_days,
    })
}

fn read_logs_count(logs: &toml::Value, key: &str) -> Option<u64> {
    read_whole_number_or_warn(
        logs.get(key),
        &format!("[logs].{key}"),
        &format!("{key} must be a non-negative whole number (0 = no limit)"),
    )
}

fn read_logs_max_bytes(logs: &toml::Value) -> Option<u64> {
    let Some(value) = logs.get("max_bytes") else {
        return parse_byte_size(DEFAULT_MAX_BYTES);
    };
    parse_max_bytes_value(value).unwrap_or_else(|msg| {
        warn_config_once(&format!(
            "could not parse [logs].max_bytes: {msg} (got {value}); using {DEFAULT_MAX_BYTES}"
        ));
        parse_byte_size(DEFAULT_MAX_BYTES)
    })
}

const fn stored_cap(parsed: Option<u64>, default_cap: u64) -> Option<u64> {
    match parsed {
        Some(0) => None,
        Some(n) => Some(n),
        None => Some(default_cap),
    }
}

pub(crate) fn parse_max_bytes_value(value: &toml::Value) -> Result<Option<u64>, String> {
    match value {
        toml::Value::String(s) if s.trim().is_empty() => Ok(None),
        toml::Value::String(s) => parse_byte_size(s.trim())
            .map(Some)
            .ok_or_else(|| MAX_BYTES_EXPECTED.to_string()),
        _ => Err(MAX_BYTES_EXPECTED.to_string()),
    }
}

pub use crate::byte_size::parse_byte_size;

#[cfg(test)]
#[path = "log_gc_config_tests.rs"]
mod log_gc_config_tests;
