use crate::agent_process::AuthError;
use crate::backends::bridge_sdk::BridgeSpawnArgs;
use crate::config::model_id::{ModelBackend, ParsedModel};

use super::agent_backend::backend_lifecycle_trait::{BackendLifecycle, SpawnFuture};
use super::agent_backend::sdk_session::SdkSession;

pub(super) struct ClaudeLifecycle;
pub(super) struct AgyLifecycle;

impl BackendLifecycle for ClaudeLifecycle {
    fn supports_thinking_wire(&self) -> bool {
        false
    }
    fn supports_service_wire(&self) -> bool {
        false
    }
    fn tracks_resume_agent_id(&self) -> bool {
        false
    }

    fn ensure_authenticated(&self, model: &ParsedModel) -> Result<(), AuthError> {
        debug_assert_eq!(model.backend, ModelBackend::Claude);
        crate::backends::claude_sdk::ensure_claude_authenticated()
    }

    fn spawn_session<'a>(
        &self,
        args: BridgeSpawnArgs<'a>,
        _resume_agent_id: Option<&'a str>,
        _service: Option<&'a str>,
    ) -> SpawnFuture<'a> {
        Box::pin(async move {
            crate::backends::claude_sdk::spawn_bridge(args)
                .await
                .map(SdkSession::new)
        })
    }
}

impl BackendLifecycle for AgyLifecycle {
    fn supports_thinking_wire(&self) -> bool {
        false
    }
    fn supports_service_wire(&self) -> bool {
        false
    }
    fn tracks_resume_agent_id(&self) -> bool {
        false
    }

    fn ensure_authenticated(&self, model: &ParsedModel) -> Result<(), AuthError> {
        debug_assert_eq!(model.backend, ModelBackend::Agy);
        crate::backends::agy_cli::ensure_agy_authenticated()
    }

    fn spawn_session<'a>(
        &self,
        args: BridgeSpawnArgs<'a>,
        _resume_agent_id: Option<&'a str>,
        _service: Option<&'a str>,
    ) -> SpawnFuture<'a> {
        Box::pin(async move {
            crate::backends::agy_cli::spawn_session(args)
                .await
                .map(SdkSession::new)
        })
    }
}
