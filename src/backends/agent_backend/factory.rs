use crate::agent_process::AgentIoOptions;
use crate::config::model_id::ParsedModel;

use super::agent_backend::sdk_client::SdkClient;

pub fn build_agent_backend(
    model: ParsedModel,
    max_backend_retries: std::num::NonZeroU32,
    emit_stdout_markdown: bool,
) -> SdkClient {
    let io = AgentIoOptions::Tee {
        emit_stdout_markdown,
    };
    SdkClient::with_max_retries(model, io, max_backend_retries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model_id::{ModelBackend, parse_model_id};
    use crate::sync_recover::MutexExt;

    fn sample_model(id: &str) -> ParsedModel {
        parse_model_id(id).expect("model")
    }

    #[test]
    fn build_agent_backend_selects_cursor_sdk() {
        let model = sample_model("cursor:auto");
        let backend =
            build_agent_backend(model.clone(), std::num::NonZeroU32::new(3).unwrap(), false);
        assert!(matches!(backend.model.backend, ModelBackend::Cursor));
        assert_eq!(
            backend.model.canonical(),
            model.canonical(),
            "SdkClient must keep prefixed model id for COST rate lookup"
        );
        assert!(
            backend.model.canonical().contains(':'),
            "expected prefixed model id, got {}",
            backend.model.canonical()
        );
        let mut client = backend;
        let timing = client.attach_run_timing_for_session();
        let rates = timing.lock_recover().token_cost_rates;
        let expected = crate::config::malvin_config_file::load_malvin_config()
            .token_cost_rates_for("cursor:auto");
        assert_eq!(rates, expected);
    }
    #[test]
    fn build_agent_backend_selects_pi_when_prefixed_and_build_agent_backend_selects_codex_when_prefixed()
     {
        {
            let model = sample_model("pi:openai/gpt-4o");
            let backend = build_agent_backend(model, std::num::NonZeroU32::new(3).unwrap(), false);
            assert!(matches!(backend.model.backend, ModelBackend::Pi));
            assert_eq!(backend.model.canonical(), "pi:openai/gpt-4o");
        }
        {
            let model = sample_model("codex:gpt-5.6");
            let backend = build_agent_backend(model, std::num::NonZeroU32::new(3).unwrap(), false);
            assert!(matches!(backend.model.backend, ModelBackend::Codex));
            assert_eq!(backend.model.canonical(), "codex:gpt-5.6");
        }
    }
}
