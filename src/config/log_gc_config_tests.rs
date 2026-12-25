use super::*;

#[test]
fn parse_logs_gc_config_max_count_contract() {
    let default_count = LogsGcConfig::default().max_count;
    let cases: &[(&str, Option<u64>)] = &[
        ("[logs]\n", default_count),
        ("[logs]\nmax_count = 500\n", Some(500)),
        ("[logs]\nmax_count = 0\n", None),
        ("[logs]\nmax_count = true\n", default_count),
    ];
    for (toml, want_count) in cases {
        let cfg = parse_logs_gc_config(toml).expect("parse");
        assert_eq!(cfg.max_count, *want_count, "toml={toml:?}");
    }
}

#[test]
fn parse_logs_gc_config_reads_toml_section() {
    let cfg =
        parse_logs_gc_config("[logs]\nmax_age_days = 7\nmax_bytes = \"1MiB\"\n").expect("parse");
    assert_eq!(cfg.max_age_days, Some(7));
    assert_eq!(cfg.max_bytes, parse_byte_size("1MiB"));
    assert_eq!(cfg.max_count, LogsGcConfig::default().max_count);
}

#[test]
fn parse_logs_gc_config_max_age_days_contract() {
    let default_days = LogsGcConfig::default().max_age_days;
    let cases: &[(&str, Option<u64>)] = &[
        ("[logs]\n", default_days),
        ("[logs]\nmax_age_days = 7\n", Some(7)),
        ("[logs]\nmax_age_days = \"14\"\n", Some(14)),
        ("[logs]\nmax_age_days = 0\n", None),
        ("[logs]\nmax_age_days = true\n", default_days),
        ("[logs]\nmax_age_days = 3.5\n", default_days),
        ("[logs]\nmax_age_days = []\n", default_days),
        ("[logs]\n[logs.nested]\nmax_age_days = 99\n", default_days),
    ];
    for (toml, want_days) in cases {
        let cfg = parse_logs_gc_config(toml).expect("parse");
        assert_eq!(cfg.max_age_days, *want_days, "toml={toml:?}");
    }
}
#[test]
fn parse_max_bytes_value_rejects_non_string_and_parse_max_bytes_value_empty_string_means_unlimited()
{
    {
        let err = parse_max_bytes_value(&toml::Value::Integer(1)).unwrap_err();
        assert!(err.contains("string"));
    }
    {
        assert_eq!(
            parse_max_bytes_value(&toml::Value::String(String::new())).unwrap(),
            None
        );
    }
}

#[test]
fn invalid_max_bytes_falls_back_for_that_key_only() {
    let default_bytes = LogsGcConfig::default().max_bytes;
    for bad in ["\"4gib\"", "4294967296", "\"1.5GiB\"", "true"] {
        let toml = format!("[logs]\nmax_age_days = 0\nmax_count = 0\nmax_bytes = {bad}\n");
        let cfg = parse_logs_gc_config(&toml).expect("a bad max_bytes must not fail [logs]");
        assert_eq!(cfg.max_age_days, None, "toml={toml:?}");
        assert_eq!(cfg.max_count, None, "toml={toml:?}");
        assert_eq!(cfg.max_bytes, default_bytes, "toml={toml:?}");
    }
}

#[test]
fn parse_logs_gc_config_trim_age_days_contract() {
    let cases: &[(&str, Option<u64>)] = &[
        ("[logs]\n", Some(7)),
        ("[logs]\ntrim_age_days = 14\n", Some(14)),
        ("[logs]\ntrim_age_days = 0\n", None),
        ("[logs]\ntrim_age_days = -1\n", Some(7)),
    ];
    for (toml, want_days) in cases {
        let cfg = parse_logs_gc_config(toml).expect("parse");
        assert_eq!(cfg.trim_age_days, *want_days, "toml={toml:?}");
    }
}
