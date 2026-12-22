use std::collections::HashMap;

use chrono::NaiveDate;

use crate::cli::router_flow::{RouterArgs, run_router};
use crate::cli::{RouterOpts, SharedOpts};
use crate::config::cost_dates::{costs_are_stale, format_costs_date, local_today};
use crate::config::malvin_config_file::{MalvinConfig, load_malvin_config};
use crate::config::model_id::ParsedModel;
use malvin::prompts::{PromptError, PromptStore};

const SET_COSTS_PROMPT: &str = "set_costs.md";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CostSetupMode {
    Auto,
    Disabled,
    Refresh,
}

impl CostSetupMode {
    pub(crate) const fn from_shared(shared: &SharedOpts) -> Self {
        if shared.refresh_costs {
            Self::Refresh
        } else if shared.no_auto_costs {
            Self::Disabled
        } else {
            Self::Auto
        }
    }
}

trait CostConfigStore {
    fn load(&mut self) -> MalvinConfig;
    fn stamp(&mut self, key: &str, date: NaiveDate) -> Result<(), String>;
}

struct HomeConfigStore;

impl CostConfigStore for HomeConfigStore {
    fn load(&mut self) -> MalvinConfig {
        load_malvin_config()
    }

    fn stamp(&mut self, key: &str, date: NaiveDate) -> Result<(), String> {
        crate::config::cost_stamp::write_costs_updated(
            &crate::workspace::workspace_paths::malvin_home_config_path(),
            key,
            date,
        )
    }
}

fn rates_are_unset(config: &MalvinConfig, model: &ParsedModel) -> bool {
    !config.token_cost_rates.contains_key(&model.identity_key())
}

fn rates_updated(config: &MalvinConfig, model: &ParsedModel) -> Option<NaiveDate> {
    config
        .token_costs_updated
        .get(&model.identity_key())
        .copied()
}

fn model_has_live_costs(model: &ParsedModel) -> bool {
    model.pi_provider_and_model().is_some_and(|(provider, _)| {
        provider.eq_ignore_ascii_case("openrouter") || provider.eq_ignore_ascii_case("portkey")
    })
}

struct CostSetupEnv<'a> {
    model: &'a ParsedModel,
    mode: CostSetupMode,
    today: NaiveDate,
}

fn should_setup_costs(config: &MalvinConfig, env: &CostSetupEnv<'_>) -> bool {
    if model_has_live_costs(env.model) {
        return false;
    }
    match env.mode {
        CostSetupMode::Disabled => false,
        CostSetupMode::Refresh => true,
        CostSetupMode::Auto => {
            config.auto_setup_costs
                && (rates_are_unset(config, env.model)
                    || costs_are_stale(rates_updated(config, env.model), env.today))
        }
    }
}

fn setup_reason(config: &MalvinConfig, env: &CostSetupEnv<'_>) -> String {
    let model = env.model.canonical();
    if env.mode == CostSetupMode::Refresh {
        return format!("refreshing token costs for {model} (--refresh-costs)");
    }
    if rates_are_unset(config, env.model) {
        return format!("looking up token costs for {model}: none configured");
    }
    let why = rates_updated(config, env.model).map_or_else(
        || "no costs_updated date".to_string(),
        |date| {
            format!(
                "costs_updated = {} is a month old or more",
                format_costs_date(date)
            )
        },
    );
    format!("refreshing token costs for {model}: {why}")
}

enum CostSetupOutcome {
    Completed,
    Failed(String),
}

fn skip_automatic_cost_setup() -> bool {
    cfg!(test) || crate::agent_process::test_no_real_agent_enabled()
}

fn render_set_costs_request(model: &ParsedModel) -> Result<String, String> {
    let store = PromptStore::default_store();
    store.ensure_defaults().map_err(|e: PromptError| e.0)?;
    store
        .validate_exists(SET_COSTS_PROMPT)
        .map_err(|e: PromptError| e.0)?;
    let mut ctx = HashMap::new();
    ctx.insert("model_id".to_string(), model.canonical());
    store
        .render_prompt_only(SET_COSTS_PROMPT, &ctx)
        .map(|text| text.trim().to_string())
        .map_err(|e: PromptError| e.0)
}

fn warn_failed_setup(err: &str) {
    let line = if err.is_empty() {
        "automatic token-cost setup did not complete; continuing with configured rates".to_string()
    } else {
        format!(
            "automatic token-cost setup did not complete; continuing with configured rates: {err}"
        )
    };
    crate::output::print_log_warning(&line);
}

fn record_cost_setup_outcome(
    env: &CostSetupEnv<'_>,
    outcome: CostSetupOutcome,
    store: &mut impl CostConfigStore,
) {
    if let CostSetupOutcome::Failed(err) = &outcome {
        warn_failed_setup(err);
    }
    let refreshed = store.load();
    if rates_are_unset(&refreshed, env.model) {
        crate::output::print_log_warning("token costs remain unset after automatic setup");
        return;
    }
    if matches!(outcome, CostSetupOutcome::Completed) {
        let key = env.model.identity_key();
        if let Err(err) = store.stamp(&key, env.today) {
            crate::output::print_log_warning(&format!(
                "could not record costs_updated for {key}: {err}"
            ));
        }
    }
}

fn prepare_cost_setup(env: &CostSetupEnv<'_>, store: &mut impl CostConfigStore) -> bool {
    let config = store.load();
    if env.mode == CostSetupMode::Refresh && model_has_live_costs(env.model) {
        crate::output::print_log_warning(&format!(
            "--refresh-costs: {} is priced live by its provider; nothing to refresh",
            env.model.canonical()
        ));
    }
    if !should_setup_costs(&config, env) {
        return false;
    }
    crate::output::print_stderr_line(crate::output::MALVIN_WHO, &setup_reason(&config, env));
    true
}

fn router_for_cost_setup(router: &RouterOpts) -> RouterOpts {
    crate::cli::init_flow::router_for_init_bootstrap(router)
}

async fn run_set_costs_workflow(shared: &SharedOpts, router: &RouterOpts) -> Result<(), String> {
    let request = render_set_costs_request(shared.model.first())?;
    let setup_router = router_for_cost_setup(router);
    run_router(
        RouterArgs {
            request: Some(request),
            max_loops: crate::cli::init_flow::effective_init_max_loops(router.max_loops),
        },
        crate::cli::AgentRouteOpts {
            shared,
            router: &setup_router,
        },
    )
    .await
    .map_err(|error| error.to_string())
}

pub(super) async fn maybe_run_cost_setup(shared: &SharedOpts, router: &RouterOpts) {
    if skip_automatic_cost_setup() {
        return;
    }
    let env = CostSetupEnv {
        model: shared.model.first(),
        mode: CostSetupMode::from_shared(shared),
        today: local_today(),
    };
    if !prepare_cost_setup(&env, &mut HomeConfigStore) {
        return;
    }
    let outcome = match run_set_costs_workflow(shared, router).await {
        Ok(()) => CostSetupOutcome::Completed,
        Err(err) => CostSetupOutcome::Failed(err),
    };
    record_cost_setup_outcome(&env, outcome, &mut HomeConfigStore);
}

#[cfg(test)]
#[path = "auto_costs_flow_tests.rs"]
mod auto_costs_flow_tests;
