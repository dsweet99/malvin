
use std::time::Duration;

use crate::command_output_timeout::timeout_ms_from_env;
use crate::config::model_id::ModelBackend;

pub const DEFAULT_MODEL_LIST_TIMEOUT_MS: u64 = 60_000;

#[must_use]
pub const fn model_list_timeout_env_key(backend: ModelBackend) -> &'static str {
    match backend {
        ModelBackend::Cursor => "MALVIN_CURSOR_LIST_MODELS_TIMEOUT_MS",
        ModelBackend::Pi => "MALVIN_PI_LIST_MODELS_TIMEOUT_MS",
        ModelBackend::Codex => "MALVIN_CODEX_LIST_MODELS_TIMEOUT_MS",
        ModelBackend::Claude => "MALVIN_CLAUDE_LIST_MODELS_TIMEOUT_MS",
        ModelBackend::Agy => "MALVIN_AGY_LIST_MODELS_TIMEOUT_MS",
    }
}

#[must_use]
pub fn model_list_timeout(backend: ModelBackend) -> Duration {
    timeout_ms_from_env(
        model_list_timeout_env_key(backend),
        DEFAULT_MODEL_LIST_TIMEOUT_MS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_backend_has_its_own_override_and_a_shared_default() {
        let _lock = crate::test_support::test_utils::test_env_lock();
        crate::agent_process::with_env("MALVIN_PI_LIST_MODELS_TIMEOUT_MS", Some("123"), || {
            crate::agent_process::with_env("MALVIN_AGY_LIST_MODELS_TIMEOUT_MS", None, || {
                assert_eq!(
                    model_list_timeout(ModelBackend::Pi),
                    Duration::from_millis(123)
                );
                assert_eq!(
                    model_list_timeout(ModelBackend::Agy),
                    Duration::from_millis(DEFAULT_MODEL_LIST_TIMEOUT_MS)
                );
            });
        });
    }
}
