use crate::agent_process::AuthError;
use crate::backends::bridge_sdk::BridgeSpawnArgs;
use crate::config::model_id::{ModelBackend, ParsedModel};

pub(crate) use super::agent_backend::backend_lifecycle_trait::{BackendLifecycle, SpawnFuture};
use super::agent_backend::sdk_session::SdkSession;

struct CursorLifecycle;
struct PiLifecycle;
struct CodexLifecycle;

#[must_use]
pub(crate) const fn backend_lifecycle(backend: ModelBackend) -> &'static dyn BackendLifecycle {
    match backend {
        ModelBackend::Cursor => &CursorLifecycle,
        ModelBackend::Pi => &PiLifecycle,
        ModelBackend::Codex => &CodexLifecycle,
        ModelBackend::Claude => &super::agent_backend::backend_lifecycle_sdk::ClaudeLifecycle,
        ModelBackend::Agy => &super::agent_backend::backend_lifecycle_sdk::AgyLifecycle,
    }
}

impl BackendLifecycle for CursorLifecycle {
    fn supports_thinking_wire(&self) -> bool {
        false
    }

    fn supports_service_wire(&self) -> bool {
        false
    }

    fn tracks_resume_agent_id(&self) -> bool {
        true
    }

    fn ensure_authenticated(&self, model: &ParsedModel) -> Result<(), AuthError> {
        debug_assert_eq!(model.backend, ModelBackend::Cursor);
        crate::backends::cursor_sdk::ensure_sdk_authenticated()
    }

    fn spawn_session<'a>(
        &self,
        args: BridgeSpawnArgs<'a>,
        resume_agent_id: Option<&'a str>,
        _service: Option<&'a str>,
    ) -> SpawnFuture<'a> {
        Box::pin(async move {
            crate::backends::cursor_sdk::spawn_bridge(args, resume_agent_id)
                .await
                .map(SdkSession::new)
        })
    }
}

impl BackendLifecycle for PiLifecycle {
    fn supports_thinking_wire(&self) -> bool {
        true
    }

    fn supports_service_wire(&self) -> bool {
        false
    }

    fn tracks_resume_agent_id(&self) -> bool {
        false
    }

    fn ensure_authenticated(&self, model: &ParsedModel) -> Result<(), AuthError> {
        debug_assert_eq!(model.backend, ModelBackend::Pi);
        crate::backends::pi_backend::ensure_npm_pi_authenticated(&model.canonical())
    }

    fn spawn_session<'a>(
        &self,
        args: BridgeSpawnArgs<'a>,
        _resume_agent_id: Option<&'a str>,
        _service: Option<&'a str>,
    ) -> SpawnFuture<'a> {
        Box::pin(async move {
            crate::backends::pi_backend::spawn_bridge(args)
                .await
                .map(SdkSession::new)
        })
    }
}

impl BackendLifecycle for CodexLifecycle {
    fn supports_thinking_wire(&self) -> bool {
        true
    }

    fn supports_service_wire(&self) -> bool {
        true
    }

    fn tracks_resume_agent_id(&self) -> bool {
        false
    }

    fn ensure_authenticated(&self, model: &ParsedModel) -> Result<(), AuthError> {
        debug_assert_eq!(model.backend, ModelBackend::Codex);
        crate::backends::codex_sdk::ensure_codex_authenticated()
    }

    fn spawn_session<'a>(
        &self,
        args: BridgeSpawnArgs<'a>,
        _resume_agent_id: Option<&'a str>,
        service: Option<&'a str>,
    ) -> SpawnFuture<'a> {
        Box::pin(async move {
            crate::backends::codex_sdk::spawn_bridge(args, service)
                .await
                .map(SdkSession::new)
        })
    }
}

#[cfg(test)]
#[path = "backend_lifecycle_tests.rs"]
mod tests;
