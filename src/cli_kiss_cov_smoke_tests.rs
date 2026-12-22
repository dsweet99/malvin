#[test]
fn smoke_cov_cli_cli_units_0() {
    let _: Option<crate::cli::exit::Exit> = None;
    let _: Option<crate::cli::init_flow::InitWorkflowOpts> = None;
}

#[test]
fn smoke_cov_cli_cli_units_1a() {
    let _: Option<crate::cli::repo_checks::RepoGateOutput> = None;
    let _: Option<crate::cli::repo_checks::RepoGateFailure> = None;
    let _: Option<crate::cli::shared_opts::SharedOpts> = None;
}

#[test]
fn smoke_cov_cli_cli_units_1b() {
    let shared = crate::cli::SharedOpts {
        model: crate::config::model_id::parse_model_id(crate::config::DEFAULT_CLI_MODEL)
            .expect("model")
            .into(),
        no_auto_costs: false,
        refresh_costs: false,
        no_emit: false,
        max_backend_retries: crate::config::DEFAULT_MAX_BACKEND_RETRIES,
        doc: false,
        advice: None,
        facts: None,
        credits: false,
        ml: crate::cli::shared_opts::MetaLoopCount::Times(1),
        remote: None,
    };
    let _ = shared.model;
}

#[test]
fn smoke_cov_cli_router_test_units() {
    if !crate::cli::workflow_router_shared_tests::artifact_storage_available() {
        eprintln!("skipping router fixture smoke test: artifact root is not writable");
        return;
    }
    let (_tmp, _store, _artifacts) =
        crate::cli::workflow_router_shared_tests::router_render_fixture("code");
    let (_tmp, _bin, _guard, _artifacts, _backups) =
        crate::cli::workflow_router_shared_tests::gate_failure_fixture(1);
    let tmp = tempfile::tempdir().expect("tmp");
    let _ = crate::cli::workflow_router_shared_tests::missing_checks_fixture(tmp.path());
    let tmp = tempfile::tempdir().expect("tmp");
    let _ = crate::cli::workflow_router_shared_tests::router_gates_restore_fixture(tmp.path());
    let tmp = tempfile::tempdir().expect("tmp");
    let _ = crate::cli::workflow_router_shared_tests::gitignore_restore_failure_fixture(tmp.path());
}
#[test]
fn smoke_cov_cli_cli_tidy_flow_units_and_smoke_cov_cli_cli_admin_units() {
    {}
    {
        let _: Option<crate::cli::AdminArgs> = None;
    }
}

#[test]
fn smoke_cov_cli_cli_symbols_a() {
    let _: Option<crate::cli::SharedOpts> = None;
    let _: Option<crate::cli::RouterOpts> = None;
    let _: Option<crate::cli::AgentRouteOpts<'_>> = None;
    let _: Option<crate::cli::Cli> = None;
    let _: Option<crate::cli::Commands> = None;
    let _: Option<crate::cli::models_cmd::ModelsArgs> = None;
    let router_args = crate::cli::router_flow::RouterArgs {
        request: None,
        max_loops: 1,
    };
    let crate::cli::router_flow::RouterArgs {
        request: router_request,
        max_loops: router_max_loops,
    } = router_args;
    assert!(router_request.is_none());
    assert_eq!(router_max_loops, 1);
    let _: Option<crate::cli::router_flow::router_flow_agent::RouterAgentIterationInput<'_>> = None;
    let _: Option<crate::cli::router_flow::router_flow_agent::RouterAgentIterationOutcome> = None;
    let _: Option<crate::cli::router_flow::router_flow_loop::RouterAgentLoopInput<'_>> = None;
    let _: Option<crate::cli::router_flow::router_flow_loop::RouterAgentLoopOutcome> = None;
}
#[test]
fn smoke_cov_cli_cli_symbols_b_and_smoke_cov_cli_cross_file_symbols_a() {
    {
        let _: Option<crate::cli::repo_checks::FakeCommandDirGuard> = None;
    }
    {}
}
