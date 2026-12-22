use std::collections::BTreeMap;

use crate::terminal_palette::TerminalTheme;

pub const DEFAULT_CONTEXT_SIZE: u32 = 8192;
pub const DEFAULT_TIME_SINCE_LAST_CALL_SECONDS: u64 = 600;

pub const TOKENS_PER_MEGATOKEN: f64 = 1_000_000.0;
const LEGACY_RATE_PREFIX: &str = "usd_per_microtoken";

#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[allow(clippy::struct_field_names)]
pub struct TokenCostRates {
    pub usd_per_megatoken_in: f64,
    pub usd_per_megatoken_out: f64,
    pub usd_per_megatoken_cache_read: f64,
    pub usd_per_megatoken_cache_write: f64,
}

impl TokenCostRates {
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn estimate_components(
        self,
        input_tokens: u64,
        output_tokens: u64,
        cache_read_tokens: u64,
        cache_write_tokens: u64,
    ) -> (f64, f64, f64, f64) {
        (
            (input_tokens as f64) * self.usd_per_megatoken_in / TOKENS_PER_MEGATOKEN,
            (output_tokens as f64) * self.usd_per_megatoken_out / TOKENS_PER_MEGATOKEN,
            (cache_read_tokens as f64) * self.usd_per_megatoken_cache_read / TOKENS_PER_MEGATOKEN,
            (cache_write_tokens as f64) * self.usd_per_megatoken_cache_write / TOKENS_PER_MEGATOKEN,
        )
    }
}

pub(crate) fn parse_theme(
    text: impl crate::config::config_toml::ConfigToml,
) -> Result<TerminalTheme, String> {
    let value = text.toml()?;
    let Some(raw) = super::read_string(value.get("theme")) else {
        return Ok(TerminalTheme::Dark);
    };
    match raw.to_ascii_lowercase().as_str() {
        "dark" => Ok(TerminalTheme::Dark),
        "light" => Ok(TerminalTheme::Light),
        other => Err(format!(
            "unsupported theme {other:?}; use \"dark\" or \"light\""
        )),
    }
}

pub(crate) fn parse_time_since_last_call_seconds(
    text: impl crate::config::config_toml::ConfigToml,
) -> Result<u64, String> {
    let value = text.toml()?;
    let Some(raw) = value.get("time_since_last_call_seconds") else {
        return Ok(DEFAULT_TIME_SINCE_LAST_CALL_SECONDS);
    };
    match super::read_u64(Some(raw)) {
        Some(n) if n > 0 => Ok(n),
        _ => Err("time_since_last_call_seconds must be a positive integer".to_string()),
    }
}

pub(crate) fn parse_context_size(
    text: impl crate::config::config_toml::ConfigToml,
) -> Result<u32, String> {
    let value = text.toml()?;
    let expected = "context_size must be a positive whole number";
    match super::read_whole_number::<u32>(value.get("context_size"), expected)? {
        None => Ok(DEFAULT_CONTEXT_SIZE),
        Some(0) => Err(format!("{expected} (got 0)")),
        Some(n) => Ok(n),
    }
}

pub(crate) struct ModelTokenCostRates {
    pub rates: BTreeMap<String, TokenCostRates>,
    pub updated: BTreeMap<String, chrono::NaiveDate>,
    pub table_errors: Vec<String>,
}

pub(crate) fn parse_model_token_cost_rates(
    text: impl crate::config::config_toml::ConfigToml,
) -> Result<ModelTokenCostRates, String> {
    let value = text.toml()?;
    let mut out = ModelTokenCostRates {
        rates: BTreeMap::new(),
        updated: BTreeMap::new(),
        table_errors: Vec::new(),
    };
    let Some(agent) = value.get("agent").and_then(toml::Value::as_table) else {
        return Ok(out);
    };
    for (provider, provider_val) in agent {
        let Some(models) = provider_val.as_table() else {
            continue;
        };
        for (model_name, model_val) in models {
            if let Some(table) = model_val.as_table() {
                add_model_rates(&mut out, (provider, model_name), table, model_val);
            }
        }
    }
    Ok(out)
}

fn is_cursor_alias_provider(provider: &str) -> bool {
    crate::config::model_id::CURSOR_ALIAS_PREFIX.strip_suffix(':') == Some(provider)
}

pub(crate) fn rates_key(provider: &str, model_name: &str) -> String {
    let provider = if is_cursor_alias_provider(provider) {
        crate::config::model_id::ModelBackend::Cursor.label()
    } else {
        provider
    };
    crate::config::model_id::model_identity_key(&format!("{provider}:{model_name}"))
}

fn add_model_rates(
    out: &mut ModelTokenCostRates,
    (provider, model_name): (&str, &str),
    table: &toml::map::Map<String, toml::Value>,
    model_val: &toml::Value,
) {
    let label = format!("{provider}.{model_name}");
    if table.keys().any(|k| k.starts_with(LEGACY_RATE_PREFIX)) {
        out.table_errors.push(format!(
            "[agent.{label}] uses {LEGACY_RATE_PREFIX}_* keys, which were renamed to \
             usd_per_megatoken_* (same values: USD per million tokens); rename them"
        ));
    }
    if !table.keys().any(|k| k.starts_with("usd_per_megatoken")) {
        return;
    }
    match token_cost_rates_from_value(model_val) {
        Ok(rates) => {
            let key = rates_key(provider, model_name);
            if is_cursor_alias_provider(provider) && out.rates.contains_key(&key) {
                return;
            }
            out.rates.insert(key.clone(), rates);
            record_costs_updated(out, (key, &label), table);
        }
        Err(e) => out.table_errors.push(format!("[agent.{label}]: {e}")),
    }
}

fn record_costs_updated(
    out: &mut ModelTokenCostRates,
    (key, label): (String, &str),
    table: &toml::map::Map<String, toml::Value>,
) {
    match crate::config::cost_dates::parse_costs_updated(table) {
        Ok(Some(date)) => {
            out.updated.insert(key, date);
        }
        Ok(None) => {
            out.updated.remove(&key);
        }
        Err(e) => {
            out.updated.remove(&key);
            out.table_errors.push(format!("[agent.{label}]: {e}"));
        }
    }
}

pub(crate) fn token_cost_rates_from_value(value: &toml::Value) -> Result<TokenCostRates, String> {
    Ok(TokenCostRates {
        usd_per_megatoken_in: non_negative_rate(
            value.get("usd_per_megatoken_in"),
            "usd_per_megatoken_in",
        )?,
        usd_per_megatoken_out: non_negative_rate(
            value.get("usd_per_megatoken_out"),
            "usd_per_megatoken_out",
        )?,
        usd_per_megatoken_cache_read: non_negative_rate(
            value.get("usd_per_megatoken_cache_read"),
            "usd_per_megatoken_cache_read",
        )?,
        usd_per_megatoken_cache_write: non_negative_rate(
            value.get("usd_per_megatoken_cache_write"),
            "usd_per_megatoken_cache_write",
        )?,
    })
}

fn non_negative_rate(value: Option<&toml::Value>, key: &str) -> Result<f64, String> {
    let Some(v) = value else {
        return Ok(0.0);
    };
    let Some(n) = super::read_f64(Some(v)).filter(|n| n.is_finite()) else {
        return Err(format!("{key} must be a finite number (got {v})"));
    };
    if n < 0.0 {
        return Err(format!("{key} must be >= 0"));
    }
    Ok(n)
}
