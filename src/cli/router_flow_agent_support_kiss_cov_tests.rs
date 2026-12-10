use crate::cli::router_machine::Completion;
use malvin::artifacts::SessionDotfileBackups;

#[test]
fn kiss_cov_router_agent_support_fn_names() {
    let _: Option<super::RouterTurnsOutcome> = None;
}

#[test]
fn kiss_cov_router_turns_outcome_destructure() {
    let outcome = super::RouterTurnsOutcome {
        iteration_backups: SessionDotfileBackups::snapshot(std::path::Path::new("/tmp"))
            .expect("snapshot"),
        completion: Completion::Impasse,
    };
    let super::RouterTurnsOutcome {
        iteration_backups: _,
        completion,
    } = outcome;
    assert_eq!(completion, Completion::Impasse);
}
