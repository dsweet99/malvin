use crate::agent_process::{AgentIoOptions, CoderPromptOptions};
use crate::backends::cursor_sdk::CursorSdkClient;

pub(super) fn mock_io() -> AgentIoOptions {
    AgentIoOptions {
        no_tee: true,
        raw_output: true,
        show_thoughts_on_stdout: false,
        emit_stdout_markdown: false,
        log_full_outgoing_prompts: false,
    }
}

pub(super) fn install_mock_bridge_env(
    mock: &std::path::Path,
) -> crate::test_support::test_utils::SavedEnvVars {
    let saved = crate::test_support::test_utils::SavedEnvVars::capture(&[
        "MALVIN_CURSOR_SDK_BRIDGE",
        "CURSOR_API_KEY",
        crate::agent_process::MALVIN_TEST_NO_REAL_AGENT_ENV,
        "MOCK_BRIDGE_ONCE_DIR",
    ]);
    unsafe {
        std::env::set_var("MALVIN_CURSOR_SDK_BRIDGE", mock);
        std::env::set_var("CURSOR_API_KEY", "test-key");
        std::env::set_var(crate::agent_process::MALVIN_TEST_NO_REAL_AGENT_ENV, "1");
    }
    saved
}

pub(super) fn mock_client(run_dir: &std::path::Path) -> CursorSdkClient {
    let mut client =
        crate::backends::cursor_sdk::cursor_sdk_client_from_raw("cursor:auto", mock_io(), 1);
    client.prompts_log_run_dir = Some(run_dir.to_path_buf());
    client
}

pub(super) async fn prompt_once(client: &mut CursorSdkClient, log: &std::path::Path) {
    client
        .active_coder_session()
        .expect("active coder session")
        .run_coder_prompt(
            "hi",
            log,
            "coder",
            CoderPromptOptions {
                llm_phase: Some(crate::run_timing::TimingPhase::Implement),
                ..CoderPromptOptions::default()
            },
        )
        .await
        .expect("prompt");
}

fn assert_usage(timing: &std::sync::Arc<std::sync::Mutex<crate::run_timing::RunTiming>>) {
    let (steps, tokens_in, tokens_out, cache_read, cache_write) = {
        let g = timing.lock().unwrap();
        (
            g.counters.steps,
            g.counters.tokens_in,
            g.counters.tokens_out,
            g.counters.cache_read,
            g.counters.cache_write,
        )
    };
    assert!(steps >= 1);
    assert_eq!(tokens_in, Some(11));
    assert_eq!(tokens_out, Some(7));
    assert_eq!(cache_read, Some(0));
    assert_eq!(cache_write, Some(0));
}

fn assert_session_timing_synced(client: &CursorSdkClient) {
    assert!(
        crate::backends::agent_backend::live_session(client)
            .and_then(|s| s.timing.as_ref())
            .is_some()
    );
}

pub(super) fn mock_bridge_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/backends/cursor_sdk/mock_bridge.js")
}

async fn run_prompt_and_assert_usage(
    client: &mut CursorSdkClient,
    tmp: &tempfile::TempDir,
    timing: &std::sync::Arc<std::sync::Mutex<crate::run_timing::RunTiming>>,
) {
    prompt_once(client, &tmp.path().join("prompts.log")).await;
    assert_usage(timing);
}

#[tokio::test]
async fn cursor_sdk_client_mock_bridge_prompt_records_usage() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let _env = install_mock_bridge_env(&mock_bridge_path());
    let tmp = tempfile::tempdir().expect("tmp");
    let mut client = mock_client(tmp.path());
    let timing = client.attach_run_timing_for_session();
    client.begin_coder_session(tmp.path()).await.expect("begin");
    run_prompt_and_assert_usage(&mut client, &tmp, &timing).await;
    assert_eq!(
        client.last_coder_prompt_agent_response().as_deref(),
        Some("mock reply")
    );
    client.end_coder_session().await.expect("end");
}

#[tokio::test]
async fn cursor_sdk_client_mock_bridge_reuses_one_process_for_many_prompts() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let _env = install_mock_bridge_env(&mock_bridge_path());
    let tmp = tempfile::tempdir().expect("tmp");
    let mut client = mock_client(tmp.path());
    let timing = client.attach_run_timing_for_session();
    client.begin_coder_session(tmp.path()).await.expect("begin");
    let log = tmp.path().join("prompts.log");
    prompt_once(&mut client, &log).await;
    assert!(client.has_open_coder_session());
    prompt_once(&mut client, &log).await;
    assert!(client.has_open_coder_session());
    let (steps, tokens_in, tokens_out) = {
        let g = timing.lock().unwrap();
        (
            g.counters.steps,
            g.counters.tokens_in,
            g.counters.tokens_out,
        )
    };
    assert!(steps >= 2);
    assert_eq!(tokens_in, Some(22));
    assert_eq!(tokens_out, Some(14));
    client.end_coder_session().await.expect("end");
    assert!(!client.has_open_coder_session());
}

#[tokio::test]
async fn cursor_sdk_warm_start_attach_after_begin_records_usage() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let _env = install_mock_bridge_env(&mock_bridge_path());
    let tmp = tempfile::tempdir().expect("tmp");
    let mut client = mock_client(tmp.path());
    client.begin_coder_session(tmp.path()).await.expect("begin");
    let timing = client.attach_run_timing_for_session();
    run_prompt_and_assert_usage(&mut client, &tmp, &timing).await;
    client.set_run_timing(Some(std::sync::Arc::clone(&timing)));
    assert_session_timing_synced(&client);
    client.end_coder_session().await.expect("end");
}

#[allow(clippy::future_not_send)]
async fn prompt_need_dm_with_capture(
    client: &mut CursorSdkClient,
    log: &std::path::Path,
) -> String {
    let _dm = crate::output::DO_DM_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::output::set_do_dm_stdout_mode(true);
    crate::output::enable_stdout_capture();
    client
        .active_coder_session()
        .expect("active coder session")
        .run_coder_prompt(
            "NEED_DM please",
            log,
            "coder",
            CoderPromptOptions {
                llm_phase: Some(crate::run_timing::TimingPhase::Implement),
                ..CoderPromptOptions::default()
            },
        )
        .await
        .expect("prompt");
    let out = crate::output::take_captured_stdout();
    crate::output::set_do_dm_stdout_mode(false);
    out
}

fn assert_dm_hello(out: &str, client: &CursorSdkClient) {
    assert_eq!(out, "Hello.");
    assert_eq!(
        client.last_coder_prompt_agent_response().as_deref(),
        Some("__MALVIN_DM_START__\nHello.\n__MALVIN_DM_END__")
    );
}

#[tokio::test]
async fn cursor_sdk_run_done_result_feeds_do_dm_stdout() {
    let _guard = crate::test_support::test_utils::test_env_lock();
    let _env = install_mock_bridge_env(&mock_bridge_path());
    let tmp = tempfile::tempdir().expect("tmp");
    let mut client = mock_client(tmp.path());
    let _ = client.attach_run_timing_for_session();
    client.begin_coder_session(tmp.path()).await.expect("begin");
    let out = prompt_need_dm_with_capture(&mut client, &tmp.path().join("prompts.log")).await;
    assert_dm_hello(&out, &client);
    client.end_coder_session().await.expect("end");
}
