use super::{
    BLACKLIST_ENV, all_blacklisted, all_blacklisted_error, blacklist, clear_for_test,
    is_blacklisted, pass_to_worker,
};
use crate::config::malvin_config_file::parse_model_list_cli_arg;

fn worker_env(command: &std::process::Command) -> Option<String> {
    command
        .get_envs()
        .find(|(key, _)| *key == BLACKLIST_ENV)
        .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
}

#[test]
fn blacklist_is_per_model_and_reaches_workers() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    clear_for_test();
    let models = parse_model_list_cli_arg("pi:a/b,claude:opus[effort=medium]").unwrap();
    let [pi, claude] = [models.first(), models.iter().nth(1).unwrap()];
    let mut command = std::process::Command::new("true");
    pass_to_worker(&mut command);
    assert_eq!(worker_env(&command), None);
    blacklist(pi);
    assert!(is_blacklisted(pi) && !is_blacklisted(claude));
    assert!(!all_blacklisted(&models));
    blacklist(claude);
    assert!(all_blacklisted(&models));
    pass_to_worker(&mut command);
    assert_eq!(
        worker_env(&command).unwrap(),
        format!("{}\n{}", claude.canonical(), pi.canonical())
    );
    assert!(all_blacklisted_error(&models).starts_with("ABORT: every model in `pi:a/b,"));
    clear_for_test();
}

#[test]
fn blacklist_ignores_bracket_override_order() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    clear_for_test();
    let models = parse_model_list_cli_arg(
        "claude:opus[effort=medium,fast=true],claude:opus[fast=true,effort=medium]",
    )
    .unwrap();
    let [typed, reversed] = [models.first(), models.iter().nth(1).unwrap()];
    blacklist(typed);
    assert!(is_blacklisted(reversed));
    assert!(all_blacklisted(&models));
    clear_for_test();
}
