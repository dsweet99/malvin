use super::Exit;
use super::entrypoint_dispatch::{
    DefaultRouteDispatch, dispatch_default_route, dispatch_refresh_costs_only,
};
use super::entrypoint_gates_only::{GatesOnlyDispatch, dispatch_gates_only_route};
use super::entrypoint_support::{dispatch_command, finish_entrypoint, prepare_cli_output};
use crate::cli::args::Cli;
use malvin::modal_run::options::ModalOptions;

#[path = "entrypoint_from_prep.rs"]
mod prep;

use prep::{
    default_route_needs_session_name, entrypoint_acquire_session, entrypoint_before_dispatch,
    entrypoint_preflight, entrypoint_sweep_stale_agent_spawn_locks, parse_cli_args_or_exit,
};

fn run_entrypoint(
    cli: Cli,
    matches: clap::ArgMatches,
    raw: &[std::ffi::OsString],
    modal: ModalOptions,
) -> Exit {
    prepare_cli_output(&cli.shared);
    if let Some(exit) = entrypoint_before_dispatch(&cli, &matches) {
        return exit;
    }
    if cli.router.verbosity() == crate::cli::shared_opts::Verbosity::Silent {
        crate::cli::router_flow::engage_prints_nothing();
    }
    if cli.shared.remote.is_some() {
        return super::entrypoint_modal::run_modal_route(&cli, raw, modal);
    }
    malvin::local_llm::housekeep_local_llms();
    entrypoint_sweep_stale_agent_spawn_locks();
    if let Some(exit) = entrypoint_preflight(&cli) {
        return exit;
    }
    let needs_session = crate::cli::config_defaults::is_gates_only_route(&cli)
        || default_route_needs_session_name(&cli);
    if needs_session {
        let _session_name_guard = match entrypoint_acquire_session() {
            Ok((session_name, guard)) => {
                malvin::set_active_agent_lock_slot(session_name);
                guard
            }
            Err(exit) => return exit,
        };
        return dispatch_after_session(cli, matches);
    }
    dispatch_after_session(cli, matches)
}

fn dispatch_after_session(cli: Cli, matches: clap::ArgMatches) -> Exit {
    use crate::cli::malvin_workflow::{MalvinWorkflow, malvin_workflow_from_cli};

    let Some(workflow) = malvin_workflow_from_cli(cli) else {
        return Exit::Success;
    };
    match workflow {
        MalvinWorkflow::Admin { admin, model } => finish_entrypoint(
            dispatch_command(
                crate::cli::Commands::Admin(admin),
                &model.canonical(),
                &matches,
            )
            .map_err(crate::cli::CliError::from),
        ),
        MalvinWorkflow::DefaultRoute {
            jobs,
            shared,
            router,
        } => finish_entrypoint(dispatch_default_route(DefaultRouteDispatch {
            jobs,
            shared: &shared,
            router: &router,
        })),
        MalvinWorkflow::RefreshCostsOnly { shared, router } => {
            finish_entrypoint(dispatch_refresh_costs_only(&shared, &router))
        }
        MalvinWorkflow::GatesOnly { shared, router } => {
            finish_entrypoint(dispatch_gates_only_route(GatesOnlyDispatch {
                shared: &shared,
                router: &router,
            }))
        }
    }
}

pub fn entrypoint_from(
    args: impl IntoIterator<Item = impl Into<std::ffi::OsString> + Clone>,
) -> Exit {
    malvin::init_from_env();
    let raw: Vec<std::ffi::OsString> = args.into_iter().map(Into::into).collect();
    let remote_alias =
        |name: &str| malvin::config::malvin_config_file::load_remote_aliases().remove(name);
    let (raw, modal) = match malvin::modal_run::options::extract_modal_options(raw, remote_alias) {
        Ok(split) => split,
        Err(e) => {
            super::entrypoint_support::print_command_error(&e);
            return Exit::Failure;
        }
    };
    match parse_cli_args_or_exit(raw.clone()) {
        Ok((cli, matches)) => run_entrypoint(cli, matches, &raw, modal),
        Err(exit) => exit,
    }
}
