use super::run_router_models;
use crate::cli::router_flow::{new_router_client, prepare_router_prompt_store};
use crate::cli::router_flow_loop::RouterAgentLoopInput;
use crate::cli::{RouterOpts, SharedOpts};
use malvin::test_support::test_utils::{SavedEnvVars, block_on_test_async, with_isolated_home};

const ONE_RETRY_ON_THE_SAME_MODEL: std::num::NonZeroU32 = std::num::NonZeroU32::new(2).unwrap();

const BRIDGE: &str = r#"
import fs from 'node:fs';
import readline from 'node:readline';
let model;
let turns = 0;
const emit = obj => process.stdout.write(JSON.stringify(obj) + '\n');
for await (const line of readline.createInterface({input: process.stdin})) {
    const req = JSON.parse(line);
    if (req.op === 'create' || req.op === 'resume') {
        model = req.model;
        fs.appendFileSync(process.env.FALLBACK_ATTEMPTS, model + '\n');
        emit({event: 'ok', agentId: 'test-agent'});
    } else if (req.op === 'send') {
        turns += 1;
        if (model === 'metered-poor' || model === 'metered-error') {
            emit({event: 'usage', usage: {inputTokens: 70, outputTokens: 7}});
            if (model === 'metered-poor') {
                emit({event: 'fatal', message: 'Insufficient funds', retryable: false});
            } else {
                emit({event: 'run_done', status: 'error', error: 'Insufficient funds'});
            }
        } else if (model.startsWith('poor') || (model.startsWith('late-poor') && turns === 2)) {
            emit({event: 'fatal', message: 'Insufficient funds: ' + model, retryable: false});
        } else if (model === 'summary-poor' && turns === 3) {
            emit({event: 'fatal', message: 'Insufficient funds', retryable: false});
        } else if (model === 'limited') {
            emit({event: 'fatal', message: 'codex RPC error: {"codexErrorInfo":"usageLimitExceeded","message":"You\u2019ve hit your usage limit."}', retryable: false});
        } else if (model === 'invalid') {
            emit({event: 'fatal', message: 'cannot use this model', retryable: false});
        } else {
            emit({event: 'usage', usage: {inputTokens: model.startsWith('late-poor') ? 100 : 10, outputTokens: 1}});
            emit({event: 'run_done', status: 'finished', result: '__MALVIN_DONE__', durationMs: 1});
        }
    } else if (req.op === 'close') {
        break;
    }
}
"#;

fn with_bridge(body: impl FnOnce(&std::path::Path)) {
    malvin::backends::cursor_sdk::node_resolve::resolve_node_bin().expect("node");
    with_isolated_home(|work| {
        let _env = SavedEnvVars::capture(&[
            "MALVIN_CURSOR_SDK_BRIDGE",
            "CURSOR_API_KEY",
            "MALVIN_TEST_NO_REAL_AGENT",
            "FALLBACK_ATTEMPTS",
        ]);
        let bridge = work.join("bridge.mjs");
        std::fs::write(&bridge, BRIDGE).unwrap();
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("MALVIN_CURSOR_SDK_BRIDGE", bridge);
            std::env::set_var("CURSOR_API_KEY", "test-key");
            std::env::set_var("FALLBACK_ATTEMPTS", work.join("attempts"));
        }
        malvin::test_support::test_utils::enable_test_fast_teardown();
        body(work);
    });
}

fn run_models(work: &std::path::Path, models: &str) -> Result<(), String> {
    run_models_with_gates(work, models, false).map(|_| ())
}

fn run_models_with_gates(
    work: &std::path::Path,
    models: &str,
    gates: bool,
) -> Result<malvin::artifacts::RunArtifacts, String> {
    let mut shared = SharedOpts::test_defaults();
    shared.model = malvin::config::malvin_config_file::parse_model_list_cli_arg(models).unwrap();
    shared.max_backend_retries = ONE_RETRY_ON_THE_SAME_MODEL;
    let artifacts = malvin::artifacts::create_run_artifacts_from_text_opts(
        "fallback test",
        Some(work),
        malvin::workspace::run_id::RunDirOptions::default(),
    )
    .unwrap();
    let store = prepare_router_prompt_store().unwrap();
    let mut client = new_router_client(&shared);
    let mut router = RouterOpts::test_defaults();
    router.gates = gates;
    block_on_test_async(run_router_models(RouterAgentLoopInput {
        client: &mut client,
        artifacts: &artifacts,
        prompt_store: &store,
        shared: &shared,
        router: &router,
        max_loops: 1,
    }))
    .map(|()| artifacts)
    .map_err(|error| error.to_string())
}

#[test]
fn funds_failure_tries_next_model_and_each_task_restarts_at_first() {
    with_bridge(|work| {
        run_models(work, "grok:poor,grok:good,grok:unused").unwrap();
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "poor\ngood\n"
        );
    });
}

#[test]
fn exhausted_models_return_last_error() {
    with_bridge(|work| {
        assert!(
            run_models(work, "grok:poor,grok:poor-again")
                .unwrap_err()
                .contains("Insufficient funds: poor-again")
        );
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "poor\npoor-again\n"
        );
    });
}

fn fallback_denial(error: &str) -> Option<malvin::agent_process::AccountDenial> {
    match malvin::agent_process::model_fallback_reason(error) {
        Some(malvin::agent_process::ModelFallbackReason::Account(denial)) => Some(denial),
        _ => None,
    }
}

fn should_fallback(error: &str) -> bool {
    fallback_denial(error).is_some()
}

#[test]
fn fallback_denial_keeps_the_denial_kind() {
    use malvin::agent_process::AccountDenial;
    assert_eq!(
        fallback_denial("You've hit your usage limit"),
        Some(AccountDenial::UsageLimit)
    );
    assert_eq!(
        fallback_denial("Insufficient funds"),
        Some(AccountDenial::Funds)
    );
    assert_eq!(
        fallback_denial("HTTP 503 from load balancer: upstream timeout exceeded"),
        None
    );
}

#[test]
fn other_failures_and_single_model_do_not_fallback() {
    with_bridge(|work| {
        assert!(
            run_models(work, "grok:invalid,grok:good")
                .unwrap_err()
                .contains("cannot use this model")
        );
        assert!(
            run_models(work, "grok:poor")
                .unwrap_err()
                .contains("Insufficient funds")
        );
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "invalid\npoor\n"
        );
    });
    let aborted = malvin::agent_post_run::PostRunError::Aborted {
        reason: "operator stopped".into(),
        detail: Some(Box::new(malvin::agent_post_run::PostRunError::Agent(
            "Insufficient funds".into(),
        ))),
    };
    assert_eq!(aborted.fallback_candidate(), None);
    let restore = malvin::agent_post_run::PostRunError::RestoreFailed {
        agent: Some("Insufficient funds".into()),
        restore: "gitignore restore: failed".into(),
    };
    assert_eq!(restore.fallback_candidate(), None);
    assert!(!should_fallback("rate limit exceeded"));
    assert!(should_fallback("Usage limit exceeded"));
    assert!(should_fallback("Your usage limit has been reached"));
    assert!(should_fallback(
        "codex RPC error: {\"codexErrorInfo\":\"usageLimitExceeded\",\"message\":\"You\u{2019}ve hit your usage limit.\"}"
    ));
    assert!(should_fallback("You're out of usage"));
    assert!(should_fallback("You've hit your usage limit"));
    assert!(should_fallback(
        "You've hit your session limit · resets 7:10pm (America/New_York)"
    ));
    assert!(should_fallback("Upgrade your plan to continue"));
}

#[test]
fn usage_limit_tries_next_model() {
    with_bridge(|work| {
        run_models(work, "grok:limited,grok:good").unwrap();
        let err = run_models(work, "grok:limited").unwrap_err();
        assert!(err.contains("usageLimitExceeded"), "{err}");
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "limited\ngood\nlimited\n"
        );
    });
}

#[test]
fn first_model_success_does_not_try_backups() {
    with_bridge(|work| {
        run_models(work, "grok:good,grok:unused").unwrap();
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "good\n"
        );
    });
}

#[test]
fn payment_failure_after_initial_turn_still_falls_back() {
    with_bridge(|work| {
        run_models(work, "grok:late-poor,grok:good").unwrap();
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "late-poor\ngood\n"
        );
    });
}

#[test]
fn gate_failure_with_payment_words_must_not_switch_models() {
    with_bridge(|work| {
        std::fs::create_dir_all(work.join(".malvin")).unwrap();
        std::fs::write(
            work.join(".malvin/gates"),
            "sh -c 'exit 1' # regression: Insufficient funds\n",
        )
        .unwrap();
        let err = run_models_with_gates(work, "grok:good,grok:unused", true).unwrap_err();
        let attempts = std::fs::read_to_string(work.join("attempts")).unwrap();
        assert!(err.contains("Workspace checks did not pass"), "{err}");
        assert_eq!(
            attempts, "good\n",
            "A failed workspace gate must not consume backup models"
        );
    });
}

#[test]
fn gate_failure_control_does_not_switch_models() {
    with_bridge(|work| {
        std::fs::create_dir_all(work.join(".malvin")).unwrap();
        std::fs::write(work.join(".malvin/gates"), "sh -c 'exit 1'\n").unwrap();
        let err = run_models_with_gates(work, "grok:good,grok:unused", true).unwrap_err();
        assert!(err.contains("Workspace checks did not pass"), "{err}");
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "good\n"
        );
    });
}

#[test]
fn missing_backend_is_blacklisted_for_the_rest_of_the_run() {
    with_bridge(|work| {
        let _env = SavedEnvVars::capture(&["MALVIN_PI"]);
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("MALVIN_PI", work.join("no-such-pi.js"));
        }
        malvin::model_blacklist::clear_for_test();
        run_models(work, "pi:openai/gpt-5,grok:good").unwrap();
        let pi = malvin::config::malvin_config_file::parse_model_list_cli_arg("pi:openai/gpt-5");
        assert!(malvin::model_blacklist::is_blacklisted(pi.unwrap().first()));
        let err = run_models(work, "pi:openai/gpt-5").unwrap_err();
        assert!(
            err.starts_with("ABORT: every model in `pi:openai/gpt-5`"),
            "{err}"
        );
        assert_eq!(
            std::fs::read_to_string(work.join("attempts")).unwrap(),
            "good\n"
        );
        malvin::model_blacklist::clear_for_test();
    });
}

#[path = "router_flow_fallback_usage_tests.rs"]
mod usage_tests;

#[path = "router_flow_fallback_terminal_tests.rs"]
mod terminal_tests;
