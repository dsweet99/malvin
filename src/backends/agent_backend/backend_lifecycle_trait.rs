use std::future::Future;
use std::pin::Pin;

use crate::agent_process::{AgentError, AuthError};
use crate::backends::bridge_sdk::BridgeSpawnArgs;
use crate::config::model_id::ParsedModel;

use super::agent_backend::sdk_session::SdkSession;

pub(crate) type SpawnFuture<'a> =
    Pin<Box<dyn Future<Output = Result<SdkSession, AgentError>> + Send + 'a>>;

pub(crate) trait BackendLifecycle: Sync {
    fn supports_thinking_wire(&self) -> bool;
    fn supports_service_wire(&self) -> bool;
    fn tracks_resume_agent_id(&self) -> bool;
    fn ensure_authenticated(&self, model: &ParsedModel) -> Result<(), AuthError>;
    fn spawn_session<'a>(
        &self,
        args: BridgeSpawnArgs<'a>,
        resume_agent_id: Option<&'a str>,
        service: Option<&'a str>,
    ) -> SpawnFuture<'a>;

    fn forgets_resume_id_on_busy_teardown(&self) -> bool {
        self.tracks_resume_agent_id()
    }
}
