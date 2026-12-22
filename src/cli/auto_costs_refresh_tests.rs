use super::{
    CostSetupMode, CostSetupOutcome, FakeStore, auto, cursor, disabled, drive, drive_store,
    env_for, open_config, parse_malvin_config, priced_config, should_setup_costs, today,
};
use crate::config::model_id::parse_model_id;

fn grok_rates_dated(date: &str) -> crate::config::malvin_config_file::MalvinConfig {
    parse_malvin_config(&format!(
        "auto_setup_costs = true\n[agent.grok.auto]\ncosts_updated = {date}\nusd_per_megatoken_in = 1.0\n"
    ))
}

#[test]
fn month_old_or_undated_rates_trigger_automatic_setup() {
    let cursor = cursor();
    assert!(should_setup_costs(
        &grok_rates_dated("2026-11-22"),
        &auto(&cursor)
    ));
    assert!(!should_setup_costs(
        &grok_rates_dated("2026-11-23"),
        &auto(&cursor)
    ));
    let undated = parse_malvin_config("[agent.grok.auto]\nusd_per_megatoken_in = 1.0\n");
    assert!(should_setup_costs(&undated, &auto(&cursor)));
    let off = parse_malvin_config(
        "auto_setup_costs = false\n[agent.grok.auto]\ncosts_updated = 2020-01-01\nusd_per_megatoken_in = 1.0\n",
    );
    assert!(!should_setup_costs(&off, &auto(&cursor)));
    assert!(!should_setup_costs(
        &grok_rates_dated("2020-01-01"),
        &disabled(&cursor)
    ));
}

#[test]
fn refresh_runs_for_fresh_rates_and_with_auto_setup_off_but_not_for_live_prices() {
    let cursor = cursor();
    let refresh = env_for(&cursor, CostSetupMode::Refresh);
    assert!(should_setup_costs(&priced_config(), &refresh));
    assert!(should_setup_costs(
        &parse_malvin_config("auto_setup_costs = false"),
        &refresh
    ));
    let live = parse_model_id("pi:openrouter/openai/gpt-4o-mini").expect("model");
    let seam = drive(
        &env_for(&live, CostSetupMode::Refresh),
        vec![open_config()],
        CostSetupOutcome::Completed,
    );
    assert!(!seam.ran);
    assert!(
        seam.stderr.contains("priced live by its provider"),
        "{}",
        seam.stderr
    );
}

#[test]
fn stale_setup_says_why_and_completed_setup_stamps_today() {
    let model = cursor();
    let seam = drive(
        &auto(&model),
        vec![grok_rates_dated("2026-10-01"), priced_config()],
        CostSetupOutcome::Completed,
    );
    assert!(seam.ran);
    assert!(
        seam.stderr
            .contains("costs_updated = 2026-10-01 is a month old or more")
    );
    assert_eq!(seam.stamps, vec![("grok:auto".to_string(), today())]);
    let refresh = drive(
        &env_for(&model, CostSetupMode::Refresh),
        vec![priced_config(), priced_config()],
        CostSetupOutcome::Completed,
    );
    assert!(refresh.stderr.contains("(--refresh-costs)"));
    assert_eq!(refresh.stamps.len(), 1);
}

#[test]
fn failed_or_empty_setup_leaves_the_date_alone_and_stamp_errors_warn() {
    let model = cursor();
    let failed = drive(
        &auto(&model),
        vec![
            grok_rates_dated("2026-10-01"),
            grok_rates_dated("2026-10-01"),
        ],
        CostSetupOutcome::Failed("boom".to_string()),
    );
    assert!(failed.ran);
    assert!(failed.stamps.is_empty());
    let empty = drive(
        &auto(&model),
        vec![open_config(), open_config()],
        CostSetupOutcome::Completed,
    );
    assert!(empty.stamps.is_empty());
    let mut store = FakeStore::new(vec![open_config(), priced_config()]);
    store.stamp_error = Some("disk full".to_string());
    let seam = drive_store(&auto(&model), store, CostSetupOutcome::Completed);
    assert!(
        seam.stderr
            .contains("could not record costs_updated for grok:auto: disk full")
    );
}

#[test]
fn mode_follows_the_command_line_flags() {
    let mut shared = crate::cli::SharedOpts::test_defaults();
    assert_eq!(CostSetupMode::from_shared(&shared), CostSetupMode::Auto);
    shared.no_auto_costs = true;
    assert_eq!(CostSetupMode::from_shared(&shared), CostSetupMode::Disabled);
    shared.no_auto_costs = false;
    shared.refresh_costs = true;
    assert_eq!(CostSetupMode::from_shared(&shared), CostSetupMode::Refresh);
}
