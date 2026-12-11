use crate::agent_process::AgentError;
use crate::backends::bridge_sdk::{ChildProcessSession, JsonLineSession, StdioChild, StreamLog};
use crate::config::model_id::ModelBackend;

pub struct AgySession {
    pub stdio: StdioChild,
    pub usage_total: std::sync::Mutex<Option<serde_json::Value>>,
}

impl std::ops::Deref for AgySession {
    type Target = StreamLog;

    fn deref(&self) -> &Self::Target {
        &self.stdio.log
    }
}

impl std::ops::DerefMut for AgySession {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.stdio.log
    }
}

impl ChildProcessSession for AgySession {
    fn stdio(&self) -> &StdioChild {
        &self.stdio
    }

    fn stdio_mut(&mut self) -> &mut StdioChild {
        &mut self.stdio
    }
}

impl JsonLineSession for AgySession {
    const BACKEND: ModelBackend = ModelBackend::Agy;
}

impl AgySession {
    pub async fn shutdown(self) -> Result<(), AgentError> {
        self.stdio.shutdown_kill_and_clear().await;
        Ok(())
    }
}
