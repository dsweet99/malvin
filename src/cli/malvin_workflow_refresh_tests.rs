use super::{MalvinWorkflow, malvin_workflow_from_cli, parse};
use crate::cli::entrypoint::entrypoint_from;
use crate::cli::{Cli, Exit};
use clap::Parser;
use malvin::test_support::test_utils::with_isolated_home;

fn refresh_only_model(argv: &[&str]) -> String {
    match malvin_workflow_from_cli(parse(argv)).expect("workflow") {
        MalvinWorkflow::RefreshCostsOnly { shared, .. } => {
            assert!(shared.refresh_costs);
            shared.model.first().canonical()
        }
        other => panic!("expected RefreshCostsOnly for {argv:?}, got {other:?}"),
    }
}

#[test]
fn refresh_costs_without_a_request_is_its_own_workflow() {
    let default_model = refresh_only_model(&["malvin", "--refresh-costs"]);
    assert!(!default_model.is_empty());
    assert_eq!(
        refresh_only_model(&["malvin", "--refresh-costs", "--model=grok:auto"]),
        "grok:auto"
    );
}

#[test]
fn refresh_costs_with_a_request_runs_the_request_with_refresh_on() {
    match malvin_workflow_from_cli(parse(&["malvin", "--refresh-costs", "Please fix it"])) {
        Some(MalvinWorkflow::DefaultRoute { jobs, shared, .. }) => {
            assert!(shared.refresh_costs);
            assert_eq!(jobs[0].text, "Please fix it");
        }
        other => panic!("expected DefaultRoute, got {other:?}"),
    }
    match malvin_workflow_from_cli(parse(&["malvin", "--refresh-costs", "-g"])) {
        Some(MalvinWorkflow::GatesOnly { shared, .. }) => assert!(shared.refresh_costs),
        other => panic!("expected GatesOnly, got {other:?}"),
    }
}

#[test]
fn refresh_costs_conflicts_with_no_auto_costs_and_admin() {
    let err = Cli::try_parse_from(["malvin", "--refresh-costs", "--no-auto-costs", "x"])
        .expect_err("conflicting flags");
    assert!(err.to_string().contains("--no-auto-costs"), "{err}");
    with_isolated_home(|_work| {
        assert_eq!(
            entrypoint_from(["malvin", "--refresh-costs", "admin", "models"]),
            Exit::Failure
        );
    });
}

#[test]
fn bare_refresh_costs_runs_instead_of_printing_help() {
    with_isolated_home(|_work| {
        let config = malvin::malvin_home_config_path();
        assert_eq!(entrypoint_from(["malvin"]), Exit::Success);
        assert!(!config.exists(), "bare help must not create the config");
        assert_eq!(
            entrypoint_from(["malvin", "--refresh-costs"]),
            Exit::Success
        );
        assert!(
            config.is_file(),
            "refresh route must materialize the config"
        );
    });
}
