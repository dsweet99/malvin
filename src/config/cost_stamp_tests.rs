use chrono::NaiveDate;

use super::{stamp_costs_updated_text, write_costs_updated};

fn day(year: i32, month: u32, day_of_month: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day_of_month).expect("calendar date")
}

const CONFIG: &str = "\
# top comment
auto_setup_costs = true

# Source: https://example.test/pricing (checked by hand)
[agent.claude.fable]  # trailing note
usd_per_megatoken_in = 10.0
usd_per_megatoken_out = 50.0

# Next table's comment stays with it.
[agent.claude.\"opus[effort=medium]\"]
costs_updated = 2026-01-01
usd_per_megatoken_in = 4.0
";

#[test]
fn stamping_inserts_after_the_header_and_keeps_every_other_line() {
    let out = stamp_costs_updated_text(CONFIG, "claude:fable", day(2026, 12, 22)).expect("stamp");
    let expected = CONFIG.replace(
        "[agent.claude.fable]  # trailing note\n",
        "[agent.claude.fable]  # trailing note\ncosts_updated = 2026-12-22\n",
    );
    assert_eq!(out, expected);
}

#[test]
fn stamping_replaces_an_existing_date_instead_of_adding_a_second_one() {
    let out = stamp_costs_updated_text(CONFIG, "claude:opus[effort=medium]", day(2026, 12, 22))
        .expect("stamp");
    assert_eq!(out, CONFIG.replace("2026-01-01", "2026-12-22"));
    assert_eq!(out.matches("costs_updated").count(), 1);
}

#[test]
fn stamping_an_unknown_model_or_a_tableless_config_is_an_error() {
    let err =
        stamp_costs_updated_text(CONFIG, "claude:haiku", day(2026, 12, 22)).expect_err("no table");
    assert!(err.contains("claude:haiku"), "{err}");
    assert!(stamp_costs_updated_text("", "claude:fable", day(2026, 12, 22)).is_err());
    let no_newline = "[agent.grok.auto]";
    let out = stamp_costs_updated_text(no_newline, "grok:auto", day(2026, 12, 22)).expect("stamp");
    assert_eq!(out, "[agent.grok.auto]\ncosts_updated = 2026-12-22\n");
}

#[test]
fn writing_a_stamp_round_trips_through_the_config_parser() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("config.toml");
    std::fs::write(&path, CONFIG).expect("write");
    write_costs_updated(&path, "claude:fable", day(2026, 12, 22)).expect("stamp file");
    let text = std::fs::read_to_string(&path).expect("read");
    assert!(text.contains("# Source: https://example.test/pricing (checked by hand)"));
    let cfg = crate::config::malvin_config_file::parse_malvin_config(&text);
    assert_eq!(
        cfg.token_costs_updated.get("claude:fable"),
        Some(&day(2026, 12, 22))
    );
    assert_eq!(
        cfg.token_costs_updated.get("claude:opus[effort=medium]"),
        Some(&day(2026, 1, 1))
    );
    assert!(write_costs_updated(&path, "claude:haiku", day(2026, 12, 22)).is_err());
    assert_eq!(std::fs::read_to_string(&path).expect("read"), text);
}
