use super::test_support::test_io;
use crate::config::model_id::ModelBackend;
use crate::config::model_id::parse_model_id;

#[test]
fn agent_backend_tracks_consecutive_errors_via_ops() {
    let model = parse_model_id("cursor:auto").expect("model");
    let mut backend = crate::backends::agent_backend::SdkClient::new(model, test_io());
    assert!(!backend.backend_error_tracker().should_stop_and_exit());
    assert!(!backend.record_backend_error("test_err"));
    assert!(!backend.record_backend_error("test_err"));
    assert!(!backend.backend_error_tracker().should_stop_and_exit());
    assert!(backend.record_backend_error("test_err"));
    assert!(backend.backend_error_tracker().should_stop_and_exit());

    backend.record_backend_success();
    assert!(!backend.backend_error_tracker().should_stop_and_exit());
    assert_eq!(backend.backend_error_tracker().consecutive_count(), 0);
}

#[test]
fn ensure_run_timing_for_session_installs_when_missing() {
    let mut backend = crate::backends::cursor_sdk::cursor_sdk_client_from_raw(
        "cursor:auto",
        test_io(),
        std::num::NonZeroU32::new(1).unwrap(),
    );
    assert!(backend.timing.is_none());
    let timing = crate::backends::agent_backend::ensure_run_timing_for_session(&mut backend);
    let again = crate::backends::agent_backend::ensure_run_timing_for_session(&mut backend);
    assert!(std::sync::Arc::ptr_eq(&timing, &again));
}

#[test]
fn kiss_witness_unified_sdk_client_and_backend() {
    let model = parse_model_id("cursor:auto").expect("model");
    let cursor = crate::backends::agent_backend::SdkClient::new(model, test_io());
    assert_eq!(cursor.model.canonical(), "cursor:auto");
    assert!(matches!(cursor.model.backend, ModelBackend::Cursor));

    let pi_model = parse_model_id("pi:openai/gpt-4o").expect("pi");
    let pi = crate::backends::agent_backend::SdkClient::new(pi_model, test_io());
    assert!(matches!(pi.model.backend, ModelBackend::Pi));

    let codex_model = parse_model_id("codex:gpt-5.6").expect("codex");
    let codex = crate::backends::agent_backend::SdkClient::new(codex_model, test_io());
    assert!(matches!(codex.model.backend, ModelBackend::Codex));

    let mut backend = cursor;
    assert!(backend.prompts_log_run_dir.is_none());
    backend.prompts_log_run_dir = Some(std::path::PathBuf::from("/tmp"));
    assert!(backend.prompts_log_run_dir.is_some());
    assert_eq!(
        backend.max_backend_retries.get(),
        crate::workspace::support_paths::DEFAULT_MAX_BACKEND_RETRIES.get()
    );
    assert!(!backend.has_open_coder_session());
    assert!(backend.coder.is_idle());
    assert!(backend.active_coder_session().is_err());
}
