use crate::agent_process::CoderPromptOptions;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::sdk_bug_helpers::{
    assert_err_has, bug_client, bug_prepare, bug_set_drain_idle_timeout_ms, expect_prompt_err,
    run_implement_prompt,
};

#[tokio::test]
async fn never_run_done_idle_timeout_tears_down_and_retries() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let (tmp, _env) = bug_prepare();
    bug_set_drain_idle_timeout_ms(200);
    let mut client = bug_client(tmp.path(), 2);
    client.begin_coder_session(tmp.path()).await.expect("begin");
    let log = tmp.path().join("prompts.log");
    let err = expect_prompt_err(&mut client, "NEVER_RUN_DONE please", &log).await;
    assert_err_has(&err, &["bridge timed out", "run_done"]);
    assert!(!client.has_open_coder_session());
    run_implement_prompt(&mut client, "hi", &log).await;
    assert_eq!(
        client.last_coder_prompt_agent_response().as_deref(),
        Some("mock reply")
    );
    client.end_coder_session().await.expect("end");
}

#[tokio::test]
async fn long_idle_never_run_done_still_blocked_at_800ms() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let (tmp, _env) = bug_prepare();
    bug_set_drain_idle_timeout_ms(5000);
    let mut client = bug_client(tmp.path(), 1);
    client.begin_coder_session(tmp.path()).await.expect("begin");
    let session = crate::backends::agent_backend::live_session(&client)
        .and_then(|s| s.as_cursor())
        .expect("session");
    let raced = tokio::time::timeout(
        std::time::Duration::from_millis(800),
        session.send_prompt("NEVER_RUN_DONE please"),
    )
    .await;
    assert!(
        raced.is_err(),
        "drain must still be blocked at 800ms when idle is 5s"
    );
    client.end_coder_session().await.expect("end");
}

#[tokio::test]
async fn keep_alive_events_do_not_trip_idle_drain_timeout() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let (tmp, _env) = bug_prepare();
    bug_set_drain_idle_timeout_ms(300);
    let mut client = bug_client(tmp.path(), 1);
    client.begin_coder_session(tmp.path()).await.expect("begin");
    let log = tmp.path().join("prompts.log");
    client
        .active_coder_session()
        .expect("active coder session")
        .run_coder_prompt(
            "KEEP_ALIVE_THEN_DONE please",
            &log,
            "coder",
            CoderPromptOptions {
                llm_phase: Some(crate::run_timing::TimingPhase::Implement),
                ..CoderPromptOptions::default()
            },
        )
        .await
        .expect("keep-alive turn must complete");
    assert_eq!(
        client.last_coder_prompt_agent_response().as_deref(),
        Some("kept-alive")
    );
    client.end_coder_session().await.expect("end");
}

#[tokio::test]
async fn injected_busy_health_extends_then_delivers_event() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let _env = crate::test_support::test_utils::SavedEnvVars::capture(&[
        "MALVIN_SDK_DRAIN_IDLE_TIMEOUT_MS",
    ]);
    bug_set_drain_idle_timeout_ms(200);
    let samples = Arc::new(AtomicUsize::new(0));
    let samples_for_health = Arc::clone(&samples);
    let started = std::time::Instant::now();
    let read = async {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        Ok::<_, crate::agent_process::AgentError>(42)
    };
    let idle = std::time::Duration::from_millis(200);
    let mut clock = crate::backends::bridge_sdk::DrainIdleClock::new(idle);
    let labels = crate::backends::bridge_sdk::DrainIdleLabels {
        prefix: "bridge timed out",
        waiting_for: "run_done",
    };
    let mut wait = crate::backends::bridge_sdk::DrainIdleWaitOpts {
        labels,
        clock: &mut clock,
        tools_in_flight: false,
    };
    let got = crate::backends::bridge_sdk::await_next_with_idle_using(&mut wait, read, move |_| {
        samples_for_health.fetch_add(1, Ordering::SeqCst);
        std::future::ready(crate::backends::bridge_sdk::DrainHealthVerdict::StillBusy)
    })
    .await
    .expect("busy health must extend until the event arrives");
    let elapsed = started.elapsed();
    assert_eq!(got, 42);
    assert_eq!(samples.load(Ordering::SeqCst), 1);
    assert!(elapsed >= std::time::Duration::from_millis(200));
    assert!(elapsed < std::time::Duration::from_millis(400));
}

#[test]
fn kiss_cov_sdk_drain_idle_cases() {
    let _ = stringify!(never_run_done_idle_timeout_tears_down_and_retries);
    let _ = stringify!(long_idle_never_run_done_still_blocked_at_800ms);
    let _ = stringify!(keep_alive_events_do_not_trip_idle_drain_timeout);
    let _ = stringify!(injected_busy_health_extends_then_delivers_event);
    let _ = stringify!(create_ack_idle_timeout_fails_begin);
    let _ = stringify!(empty_result_run_done_clears_prior_last_response);
    let _ = stringify!(kiss_cov_sdk_drain_idle_cases);
}

#[tokio::test]
async fn create_ack_idle_timeout_fails_begin() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let (tmp, _env) = bug_prepare();
    bug_set_drain_idle_timeout_ms(200);
    unsafe {
        std::env::set_var("MOCK_BRIDGE_HANG_CREATE", "1");
    }
    let mut client = bug_client(tmp.path(), 1);
    let err = client
        .begin_coder_session(tmp.path())
        .await
        .expect_err("hung create must time out");
    assert_err_has(&err, &["bridge timed out", "ok"]);
    unsafe {
        std::env::remove_var("MOCK_BRIDGE_HANG_CREATE");
    }
}

#[tokio::test]
async fn empty_result_run_done_clears_prior_last_response() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let (tmp, _env) = bug_prepare();
    let mut client = bug_client(tmp.path(), 1);
    client.begin_coder_session(tmp.path()).await.expect("begin");
    let log = tmp.path().join("prompts.log");
    run_implement_prompt(&mut client, "hi", &log).await;
    assert_eq!(
        client.last_coder_prompt_agent_response().as_deref(),
        Some("mock reply")
    );
    run_implement_prompt(&mut client, "EMPTY_RESULT_RUN_DONE please", &log).await;
    assert_eq!(
        client.last_coder_prompt_agent_response(),
        None,
        "missing RunDone.result must not leave prior turn text"
    );
    client.end_coder_session().await.expect("end");
}
