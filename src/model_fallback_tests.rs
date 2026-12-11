use super::ModelFallback;
use crate::config::malvin_config_file::parse_model_list_cli_arg;
use crate::model_blacklist::{clear_for_test, is_blacklisted};

const NOT_INSTALLED: &str = "pi backend not installed: no pi";

fn outcome(slug: &str) -> Result<String, String> {
    match slug {
        "missing/a" | "missing/b" => Err(NOT_INSTALLED.to_string()),
        "poor/a" => Err("Insufficient funds".to_string()),
        slug => Ok(slug.to_string()),
    }
}

fn run(models: &str, attempts: &mut Vec<String>) -> Result<String, String> {
    let models = parse_model_list_cli_arg(models).unwrap();
    let mut fallback = ModelFallback::start(&models)?;
    loop {
        let slug = &fallback.current().slug;
        attempts.push(slug.clone());
        match outcome(slug) {
            Ok(text) => return Ok(text),
            Err(error) => fallback.after_failure(error)?,
        }
    }
}

#[test]
fn missing_backend_blacklists_the_model_for_later_lists() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    clear_for_test();
    let mut attempts = Vec::new();
    assert_eq!(
        run("pi:missing/a,pi:good/a", &mut attempts).unwrap(),
        "good/a"
    );
    assert_eq!(
        run("pi:missing/a,pi:good/b", &mut attempts).unwrap(),
        "good/b"
    );
    assert_eq!(attempts, ["missing/a", "good/a", "good/b"]);
    let models = parse_model_list_cli_arg("pi:missing/a").unwrap();
    assert!(is_blacklisted(models.first()));
    clear_for_test();
}

#[test]
fn all_blacklisted_models_abort_without_retrying() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    clear_for_test();
    let mut attempts = Vec::new();
    let error = run("pi:missing/a,pi:missing/b", &mut attempts).unwrap_err();
    assert!(error.starts_with("ABORT: every model in"), "{error}");
    assert!(error.ends_with(NOT_INSTALLED), "{error}");
    let error = run("pi:missing/b,pi:missing/a", &mut attempts).unwrap_err();
    assert!(error.starts_with("ABORT: every model in"), "{error}");
    assert_eq!(attempts, ["missing/a", "missing/b"]);
    clear_for_test();
}

#[test]
fn account_denials_fall_back_but_are_retried_by_later_lists() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    clear_for_test();
    let mut attempts = Vec::new();
    assert_eq!(run("pi:poor/a,pi:good/a", &mut attempts).unwrap(), "good/a");
    assert_eq!(
        run("pi:poor/a", &mut attempts).unwrap_err(),
        "Insufficient funds"
    );
    let error = run("pi:missing/a,pi:poor/a", &mut attempts).unwrap_err();
    assert_eq!(error, "Insufficient funds");
    assert_eq!(
        attempts,
        ["poor/a", "good/a", "poor/a", "missing/a", "poor/a"]
    );
    clear_for_test();
}
