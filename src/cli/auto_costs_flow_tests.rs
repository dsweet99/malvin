use std::cell::{Cell, RefCell};

use super::{
    CostSetupEnv, CostSetupOutcome, prepare_cost_setup, record_cost_setup_outcome,
    render_set_costs_request, router_for_cost_setup, should_setup_costs, skip_automatic_cost_setup,
};
use crate::config::malvin_config_file::{MalvinConfig, parse_malvin_config};
use crate::config::model_id::{ParsedModel, parse_model_id};
use crate::test_support::test_stderr_capture::capture_stderr_output;

fn cursor() -> ParsedModel {
    parse_model_id("grok:auto").expect("model")
}

fn open_config() -> MalvinConfig {
    parse_malvin_config("auto_setup_costs = true")
}

fn priced_config() -> MalvinConfig {
    parse_malvin_config("[agent.grok.auto]\nusd_per_megatoken_in = 1.0")
}

fn config(auto_setup_costs: bool) -> MalvinConfig {
    parse_malvin_config(&format!("auto_setup_costs = {auto_setup_costs}"))
}

fn env_for(model: &ParsedModel, disabled: bool) -> CostSetupEnv<'_> {
    CostSetupEnv { model, disabled }
}

struct Seam {
    ran: bool,
    loads: usize,
    stderr: String,
}

fn apply_cost_setup<S, L>(env: &CostSetupEnv<'_>, run: S, mut load: L)
where
    S: FnOnce(&ParsedModel) -> CostSetupOutcome,
    L: FnMut() -> MalvinConfig,
{
    if !prepare_cost_setup(env, &mut load) {
        return;
    }
    record_cost_setup_outcome(env, run(env.model), &mut load);
}

fn drive(env: &CostSetupEnv<'_>, configs: Vec<MalvinConfig>, outcome: CostSetupOutcome) -> Seam {
    let loads = Cell::new(0_usize);
    let ran = Cell::new(false);
    let pending = RefCell::new(configs);
    let stderr = capture_stderr_output(|| {
        apply_cost_setup(
            env,
            |_| {
                ran.set(true);
                outcome
            },
            || {
                loads.set(loads.get() + 1);
                pending.borrow_mut().remove(0)
            },
        );
    });
    Seam {
        ran: ran.get(),
        loads: loads.get(),
        stderr,
    }
}

fn rendered_request_names_the_model_and_forbids_repo_edits() {
    let text = render_set_costs_request(&cursor()).expect("render");
    assert!(text.contains("grok:auto"));
    assert!(text.contains("~/.malvinconf/config.toml"));
    assert!(text.contains("Do not change repository files"));
    assert!(!text.contains("{{"));
}

fn setup_is_guarded_by_switches_live_prices_and_configured_rates() {
    let cursor = cursor();
    assert!(should_setup_costs(&config(true), &cursor, false));
    assert!(!should_setup_costs(&config(false), &cursor, false));
    assert!(!should_setup_costs(&config(true), &cursor, true));

    let openrouter = parse_model_id("pi:openrouter/openai/gpt-4o-mini").expect("model");
    let portkey = parse_model_id("pi:portkey/openai/gpt-4o-mini").expect("model");
    assert!(!should_setup_costs(&config(true), &openrouter, false));
    assert!(!should_setup_costs(&config(true), &portkey, false));

    let priced = parse_malvin_config("[agent.grok.auto]\nusd_per_megatoken_in = 1.0");
    assert!(!should_setup_costs(&priced, &cursor, false));
}

fn failed_workflow_without_detail_uses_the_plain_warning() {
    let model = cursor();
    let seam = drive(
        &env_for(&model, false),
        vec![open_config(), priced_config()],
        CostSetupOutcome::Failed(String::new()),
    );
    assert!(seam.ran);
    assert!(
        seam.stderr.contains(
            "automatic token-cost setup did not complete; continuing with configured rates"
        )
    );
    assert!(!seam.stderr.contains("rates:"));
    assert!(!seam.stderr.contains("remain unset"));
}

fn failed_workflow_reloads_config_and_warns() {
    let model = cursor();
    let seam = drive(
        &env_for(&model, false),
        vec![open_config(), open_config()],
        CostSetupOutcome::Failed("render failed".to_string()),
    );
    assert!(seam.ran);
    assert_eq!(seam.loads, 2);
    assert!(
        seam.stderr.contains(
            "automatic token-cost setup did not complete; continuing with configured rates: render failed"
        )
    );
    assert!(
        seam.stderr
            .contains("token costs remain unset after automatic setup")
    );
}

fn completed_workflow_reloads_saved_rates_without_a_warning() {
    let model = cursor();
    let seam = drive(
        &env_for(&model, false),
        vec![open_config(), priced_config()],
        CostSetupOutcome::Completed,
    );
    assert!(seam.ran);
    assert_eq!(seam.loads, 2);
    assert_eq!(seam.stderr, "");
}

fn completed_workflow_warns_when_reloaded_rates_stay_unset() {
    let model = cursor();
    let seam = drive(
        &env_for(&model, false),
        vec![open_config(), open_config()],
        CostSetupOutcome::Completed,
    );
    assert!(seam.ran);
    assert_eq!(seam.loads, 2);
    assert!(!seam.stderr.contains("did not complete"));
    assert!(
        seam.stderr
            .contains("token costs remain unset after automatic setup")
    );
}

fn disabled_priced_and_live_models_do_not_run() {
    let cursor = cursor();
    let disabled = drive(
        &env_for(&cursor, true),
        vec![open_config()],
        CostSetupOutcome::Completed,
    );
    let priced = drive(
        &env_for(&cursor, false),
        vec![priced_config()],
        CostSetupOutcome::Completed,
    );
    let live = parse_model_id("pi:openrouter/openai/gpt-4o-mini").expect("model");
    let skipped = drive(
        &env_for(&live, false),
        vec![open_config()],
        CostSetupOutcome::Completed,
    );
    for seam in [&disabled, &priced, &skipped] {
        assert!(!seam.ran);
        assert_eq!(seam.loads, 1);
        assert_eq!(seam.stderr, "");
    }
}

fn cost_setup_router_clears_harness_gates() {
    let mut router = crate::cli::RouterOpts::test_defaults();
    router.gates = true;
    let setup = router_for_cost_setup(&router);
    assert!(!setup.gates);
    assert!(router.gates);
    assert_eq!(setup.max_loops, router.max_loops);
}

fn unit_tests_skip_the_real_cost_workflow() {
    assert!(skip_automatic_cost_setup());
}

fn cost_setup_runs_in_process_router_before_init() {
    let src = include_str!("auto_costs.rs");
    assert!(
        src.contains("run_router"),
        "cost setup must call run_router"
    );
    assert!(
        src.contains("set_costs.md"),
        "cost setup must render set_costs.md"
    );
    assert!(
        !src.contains("current_exe"),
        "cost setup must not spawn malvin"
    );
    assert!(
        !src.contains("Command::"),
        "cost setup must not spawn a process"
    );
    let dispatch = include_str!("entrypoint_dispatch.rs");
    let async_at = dispatch.find("run_async_cli").expect("async runtime");
    let cost_at = dispatch
        .find("maybe_run_cost_setup")
        .expect("cost setup call");
    let init_at = dispatch
        .find("maybe_run_init_bootstrap")
        .expect("init bootstrap");
    assert!(cost_at > async_at);
    assert!(cost_at < init_at);
}

#[test]
fn merged_rendered_request_names_the_model_and_forbids_repo_edits() {
    rendered_request_names_the_model_and_forbids_repo_edits();
    setup_is_guarded_by_switches_live_prices_and_configured_rates();
    failed_workflow_without_detail_uses_the_plain_warning();
    failed_workflow_reloads_config_and_warns();
    completed_workflow_reloads_saved_rates_without_a_warning();
    completed_workflow_warns_when_reloaded_rates_stay_unset();
    disabled_priced_and_live_models_do_not_run();
    cost_setup_router_clears_harness_gates();
    unit_tests_skip_the_real_cost_workflow();
    cost_setup_runs_in_process_router_before_init();
}

#[test]
fn zero_rates_and_unrelated_legacy_tables_count_as_configured() {
    let local = parse_model_id("pi:ollama/qwen3").expect("model");
    let unset = parse_malvin_config("auto_setup_costs = true\n");
    assert!(should_setup_costs(&unset, &local, false));
    let zero = parse_malvin_config(
        "auto_setup_costs = true\n[agent.pi.\"ollama/qwen3\"]\nusd_per_megatoken_in = 0\n\
         usd_per_megatoken_out = 0\nusd_per_megatoken_cache_read = 0\n\
         usd_per_megatoken_cache_write = 0\n",
    );
    assert!(!should_setup_costs(&zero, &local, false));
    let legacy = parse_malvin_config(
        "auto_setup_costs = true\n[agent.grok.auto]\nusd_per_megatoken_in = 3.0\n\
         [agent.grok.old]\nusd_per_microtoken_in = 1.0\n",
    );
    assert!(!should_setup_costs(&legacy, &cursor(), false));
}

#[test]
fn rates_typed_in_another_bracket_order_count_as_configured() {
    let priced = parse_malvin_config(
        "auto_setup_costs = true\n[agent.claude.\"opus[fast=true,effort=medium]\"]\n\
         usd_per_megatoken_in = 5.0\n",
    );
    for id in [
        "claude:opus[effort=medium,fast=true]",
        "claude:opus[fast=true,effort=medium]",
    ] {
        let model = parse_model_id(id).expect("model");
        assert!(!should_setup_costs(&priced, &model, false), "{id}");
    }
    let different = parse_model_id("claude:opus[fast=false,effort=medium]").expect("model");
    assert!(should_setup_costs(&priced, &different, false));
}
