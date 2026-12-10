use super::factory::build_agent_backend;
use super::test_support::test_io;
use crate::config::model_id::ModelBackend;

#[test]
fn test_io_returns_agent_io_options_with_expected_flags() {
    assert_eq!(test_io(), crate::agent_process::AgentIoOptions::Silent);
}

#[test]
fn cursor_and_pi_backends_construct_from_prefixed_models() {
    let sdk = crate::backends::cursor_sdk::cursor_sdk_client_from_raw(
        "cursor:auto",
        test_io(),
        std::num::NonZeroU32::new(1).unwrap(),
    );
    assert!(matches!(sdk.model.backend, ModelBackend::Cursor));
    let pi = {
        let model = crate::config::model_id::parse_model_id("pi:openai/gpt-4o").expect("model");
        crate::backends::agent_backend::SdkClient::new(model, test_io())
    };
    assert!(matches!(pi.model.backend, ModelBackend::Pi));
}

#[test]
fn build_agent_backend_selects_pi_for_pi_model() {
    let model = crate::config::model_id::parse_model_id("pi:openai/gpt-4o").expect("model");
    let backend = build_agent_backend(model, std::num::NonZeroU32::new(3).unwrap(), false);
    assert!(matches!(backend.model.backend, ModelBackend::Pi));
}
