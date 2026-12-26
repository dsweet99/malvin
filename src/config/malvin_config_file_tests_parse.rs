use super::{ensure_config_parent_dir, load_malvin_config};
use crate::config::malvin_config_io::read_on_disk_config_value;
use crate::test_support::test_utils::with_isolated_home;
use crate::workspace::support_paths::DEFAULT_CLI_MODEL;
use crate::workspace::workspace_paths::malvin_home_config_path;

#[test]
fn read_on_disk_config_value_rejects_invalid_toml() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        ensure_config_parent_dir(&path).expect("mkdir");
        std::fs::write(&path, "not toml").expect("write");
        assert!(read_on_disk_config_value(&path).is_err());
    });
}

#[test]
fn parse_malvin_config_falls_back_when_values_invalid_or_missing() {
    use super::{MalvinConfig, parse_malvin_config, read_string, read_whole_number};
    let cfg = parse_malvin_config("mem_limit_gb = 0\n");
    assert!(cfg.mem_limit_gb >= 1);
    assert_eq!(cfg.context_size, super::DEFAULT_CONTEXT_SIZE);
    assert_eq!(
        cfg.logs.max_age_days,
        crate::config::log_gc_config::LogsGcConfig::default().max_age_days
    );
    assert_eq!(cfg.agent.model.first().canonical(), DEFAULT_CLI_MODEL);
    let full = MalvinConfig {
        mem_limit_gb: cfg.mem_limit_gb,
        context_size: cfg.context_size,
        theme: cfg.theme,
        auto_setup_costs: cfg.auto_setup_costs,
        model_aliases: cfg.model_aliases.clone(),
        remote_aliases: cfg.remote_aliases.clone(),
        token_cost_rates: cfg.token_cost_rates.clone(),
        token_costs_updated: cfg.token_costs_updated.clone(),
        logs: cfg.logs,
        tool_io: cfg.tool_io,
        agent: cfg.agent.clone(),
        dm_on_emit: cfg.dm_on_emit.clone(),
        time_since_last_call_seconds: cfg.time_since_last_call_seconds,
        experimental: cfg.experimental,
    };
    assert_eq!(full.agent, cfg.agent);
    assert_eq!(read_string(None), None);
    assert_eq!(read_whole_number::<u32>(None, "n"), Ok(None));
}

#[test]
fn auto_setup_costs_defaults_to_true_and_accepts_false() {
    assert!(super::parse_malvin_config("").auto_setup_costs);
    assert!(!super::parse_malvin_config("auto_setup_costs = false").auto_setup_costs);
    assert!(super::parse_malvin_config("auto_setup_costs = \"no\"").auto_setup_costs);
}

#[test]
fn tool_io_is_on_unless_the_logs_section_turns_it_off() {
    for (text, on) in [
        ("", true),
        ("[logs]\nmax_count = 3", true),
        ("[logs]\ntool_io = true", true),
        ("[logs]\ntool_io = false", false),
        ("[logs]\ntool_io = \"no\"", true),
        ("tool_io = false", true),
    ] {
        assert_eq!(super::parse_malvin_config(text).tool_io, on, "{text:?}");
    }
}

#[test]
fn load_malvin_config_ignores_legacy_mpc_key() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, "mem_limit_gb = 4\nmpc = false\n").expect("write");
        let cfg = load_malvin_config();
        assert_eq!(cfg.mem_limit_gb, 4);
    });
}

#[test]
#[allow(clippy::float_cmp)]
fn parse_model_token_cost_rates_defaults_and_rejects_negative() {
    use super::{parse_malvin_config, parse_model_token_cost_rates};
    let missing = parse_model_token_cost_rates("mem_limit_gb = 4\n")
        .expect("defaults")
        .rates;
    assert!(missing.is_empty());
    let cfg = parse_malvin_config(
        "[agent.grok.auto]\nusd_per_megatoken_in = 3.0\nusd_per_megatoken_out = 15.0\nusd_per_megatoken_cache_read = 0.3\nusd_per_megatoken_cache_write = 3.75\n",
    );
    let rates = cfg.token_cost_rates_for("grok:auto");
    assert!((rates.usd_per_megatoken_in - 3.0).abs() < f64::EPSILON);
    assert!((rates.usd_per_megatoken_out - 15.0).abs() < f64::EPSILON);
    assert!((rates.usd_per_megatoken_cache_read - 0.3).abs() < f64::EPSILON);
    assert!((rates.usd_per_megatoken_cache_write - 3.75).abs() < f64::EPSILON);
    assert_eq!(
        cfg.token_cost_rates_for("grok:other"),
        super::TokenCostRates::default()
    );
    let dual = parse_malvin_config(
        "[agent.grok.auto]\nusd_per_megatoken_in = 3.0\n[agent.grok.gpt-5]\nusd_per_megatoken_out = 15.0\n",
    );
    assert!(
        (dual.token_cost_rates_for("grok:auto").usd_per_megatoken_in - 3.0).abs() < f64::EPSILON
    );
    assert!(
        (dual
            .token_cost_rates_for("grok:gpt-5")
            .usd_per_megatoken_out
            - 15.0)
            .abs()
            < f64::EPSILON
    );
    let negative =
        parse_model_token_cost_rates("[agent.grok.auto]\nusd_per_megatoken_in = -1\n").unwrap();
    assert!(negative.rates.is_empty() && negative.table_errors.len() == 1);
    let legacy =
        parse_model_token_cost_rates("[agent.grok.auto]\nusd_per_microtoken_in = 3.0\n").unwrap();
    assert!(legacy.rates.is_empty());
    assert!(
        legacy.table_errors[0].contains("usd_per_megatoken_*")
            && legacy.table_errors[0].contains("[agent.grok.auto]")
    );
    assert_eq!(
        cfg.token_cost_rates_for("auto"),
        super::TokenCostRates::default()
    );
    let pi = parse_malvin_config(
        "[agent.pi.\"openai/gpt-4o-mini\"]\nusd_per_megatoken_in = 1.5\nusd_per_megatoken_out = 2.5\n",
    );
    assert!(
        (pi.token_cost_rates_for("pi:openai/gpt-4o-mini")
            .usd_per_megatoken_in
            - 1.5)
            .abs()
            < f64::EPSILON
    );
    assert!(
        (pi.token_cost_rates_for("pi:openai/gpt-4o-mini")
            .usd_per_megatoken_out
            - 2.5)
            .abs()
            < f64::EPSILON
    );
    let nested =
        parse_model_token_cost_rates("[agent.pi.openai.gpt-4o-mini]\nusd_per_megatoken_in = 9.0\n")
            .expect("parse");
    assert!(!nested.rates.contains_key("pi:openai/gpt-4o-mini"));
    let parsed = parse_model_token_cost_rates(
        "[agent.grok.auto]\nusd_per_megatoken_in = 3.0\n\
         [agent.grok.old]\nusd_per_microtoken_in = 1.0\n\
         [agent.grok.neg]\nusd_per_megatoken_in = -1\n",
    )
    .unwrap();
    let auto = parsed.rates.get("grok:auto").expect("good table kept");
    assert!((auto.usd_per_megatoken_in - 3.0).abs() < f64::EPSILON);
    assert_eq!(parsed.rates.len(), 1);
    assert_eq!(parsed.table_errors.len(), 2);
    let mixed = parse_model_token_cost_rates(
        "[agent.grok.auto]\nusd_per_microtoken_in = 1.0\nusd_per_megatoken_in = 2.0\n",
    )
    .unwrap();
    assert!(mixed.rates.contains_key("grok:auto"));
    assert_eq!(mixed.table_errors.len(), 1);
}

#[test]
fn parse_dm_on_emit_reads_a_command_and_ignores_blank_or_missing() {
    let cfg = super::parse_malvin_config("[dm]\non_emit = \"echo {body}\"\n");
    assert_eq!(cfg.dm_on_emit.as_deref(), Some("echo {body}"));
    let blank = super::parse_malvin_config("[dm]\non_emit = \"  \"\n");
    assert_eq!(blank.dm_on_emit, None);
    let missing = super::parse_malvin_config("mem_limit_gb = 4\n");
    assert_eq!(missing.dm_on_emit, None);
    let wrong = super::parse_malvin_config("[dm]\non_emit = 1\n");
    assert_eq!(wrong.dm_on_emit, None);
    let empty_list = super::parse_malvin_config("[dm]\non_emit = []\n");
    assert_eq!(empty_list.dm_on_emit, None);
}

#[test]
fn time_since_last_call_seconds_is_parsed_and_invalid_values_fall_back() {
    use super::{DEFAULT_TIME_SINCE_LAST_CALL_SECONDS, parse_time_since_last_call_seconds};
    let set = super::parse_malvin_config("time_since_last_call_seconds = 42\n");
    assert_eq!(set.time_since_last_call_seconds, 42);
    let missing = super::parse_malvin_config("mem_limit_gb = 4\n");
    assert_eq!(
        missing.time_since_last_call_seconds,
        DEFAULT_TIME_SINCE_LAST_CALL_SECONDS
    );
    for bad in ["0", "-5", "\"soon\""] {
        let text = format!("time_since_last_call_seconds = {bad}\n");
        assert!(parse_time_since_last_call_seconds(&text).is_err(), "{bad}");
        assert_eq!(
            super::parse_malvin_config(&text).time_since_last_call_seconds,
            DEFAULT_TIME_SINCE_LAST_CALL_SECONDS
        );
    }
}

#[test]
fn read_whole_number_tells_a_missing_key_from_an_invalid_value() {
    use super::read_whole_number;
    let v = |text: &str| {
        crate::config::config_toml::parse_toml_document(text).expect("toml")["k"].clone()
    };
    assert_eq!(read_whole_number::<u64>(None, "k bad"), Ok(None));
    assert_eq!(
        read_whole_number::<u64>(Some(&v("k = 3")), "k bad"),
        Ok(Some(3))
    );
    assert_eq!(
        read_whole_number::<u64>(Some(&v("k = \"3\"")), "k bad"),
        Ok(Some(3))
    );
    for raw in ["1.5", "-1", "\"2GB\"", "true", "[]"] {
        let err =
            read_whole_number::<u32>(Some(&v(&format!("k = {raw}"))), "k bad").expect_err(raw);
        assert_eq!(err, format!("k bad (got {raw})"));
    }
}

#[test]
fn max_backend_retries_reads_new_key_legacy_key_and_rejects_zero() {
    let retries = |body: &str| {
        super::parse_malvin_config(&format!("[agent]\n{body}\n"))
            .agent
            .max_backend_retries
            .get()
    };
    let default = super::AgentConfig::default().max_backend_retries.get();
    assert_eq!(retries("max_backend_retries = 2"), 2);
    assert_eq!(retries("max_acp_retries = 4"), 4, "legacy key still read");
    assert_eq!(
        retries("max_backend_retries = 5\nmax_acp_retries = 4"),
        5,
        "new key wins"
    );
    assert_eq!(retries("max_backend_retries = 0"), default, "0 is invalid");
}

#[test]
fn invalid_max_backend_retries_keeps_the_other_agent_settings() {
    let cfg = super::parse_malvin_config(
        "[agent]\nmodel = \"claude:haiku\"\nmax_backend_retries = 1.5\n",
    );
    assert_eq!(cfg.agent.model.first().canonical(), "claude:haiku");
    assert_eq!(
        cfg.agent.max_backend_retries,
        super::AgentConfig::default().max_backend_retries
    );
}

#[test]
fn parse_model_token_cost_rates_rejects_nan_and_infinite_rates() {
    use super::parse_model_token_cost_rates;
    for raw in [
        "nan",
        "+inf",
        "-nan",
        "\"NaN\"",
        "\"inf\"",
        "\"infinity\"",
        "\"1e400\"",
    ] {
        let text = format!("[agent.grok.auto]\nusd_per_megatoken_in = {raw}\n");
        let parsed = parse_model_token_cost_rates(&text).unwrap();
        assert!(
            parsed.rates.is_empty() && parsed.table_errors.len() == 1,
            "rate {raw} must be rejected as non-finite; got rates={:?} errors={:?}",
            parsed.rates,
            parsed.table_errors
        );
        assert!(
            parsed.table_errors[0].contains("usd_per_megatoken_in must be a finite number (got "),
            "error should name the key and the rejected value: {:?}",
            parsed.table_errors
        );
    }
}

#[test]
fn cursor_alias_rate_tables_price_grok_models() {
    use super::parse_model_token_cost_rates;
    let legacy = parse_model_token_cost_rates(
        "[agent.cursor.auto]\nusd_per_megatoken_in = 3.0\n\
         [agent.cursor.gpt-5]\nusd_per_megatoken_in = 1.0\n\
         [agent.grok.gpt-5]\nusd_per_megatoken_in = 2.0\n",
    )
    .unwrap();
    let rate_in = |key: &str| legacy.rates.get(key).expect(key).usd_per_megatoken_in;
    assert!((rate_in("grok:auto") - 3.0).abs() < f64::EPSILON);
    assert!(
        (rate_in("grok:gpt-5") - 2.0).abs() < f64::EPSILON,
        "grok table wins"
    );
    assert!(!legacy.rates.keys().any(|k| k.starts_with("cursor:")));
    assert!(legacy.table_errors.is_empty(), "{:?}", legacy.table_errors);
}

#[test]
fn token_cost_rates_match_bracket_overrides_in_any_order() {
    let cfg = super::parse_malvin_config(
        "[agent.cursor.\"grok-4.7[reasoning_effort=medium,fast=false]\"]\nusd_per_megatoken_in = 2.0\n",
    );
    for id in [
        "grok:grok-4.7[reasoning_effort=medium,fast=false]",
        "grok:grok-4.7[fast=false,reasoning_effort=medium]",
        "grok:grok-4.7[ fast = false , reasoning_effort = medium ]",
    ] {
        let rate = cfg.token_cost_rates_for(id).usd_per_megatoken_in;
        assert!((rate - 2.0).abs() < f64::EPSILON, "{id} got in rate {rate}");
    }
    let other = cfg.token_cost_rates_for("grok:grok-4.7[fast=true,reasoning_effort=medium]");
    assert_eq!(other, super::TokenCostRates::default());
}
