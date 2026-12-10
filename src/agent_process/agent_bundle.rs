
pub(crate) async fn agent_backoff_sleep(d: std::time::Duration) {
    if cfg!(test) || crate::agent_process::test_no_real_agent_enabled() {
        return;
    }
    tokio::time::sleep(d).await;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentFault {
    #[default]
    Ordinary,
    SessionDead,
    CursorBusy,
    StaleAuth,
    BackendRetryLimit,
    OutputCap,
    NonRetryable,
    SessionNewInternal,
    Http2Transport,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct AgentError {
    pub message: String,
    pub fault: AgentFault,
}

impl AgentError {
    #[must_use]
    pub fn ordinary(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fault: AgentFault::Ordinary,
        }
    }

    #[must_use]
    pub fn session_dead(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fault: AgentFault::SessionDead,
        }
    }

    #[must_use]
    pub fn classified(message: impl Into<String>) -> Self {
        let message = message.into();
        let fault = crate::agent_process::classify_agent_fault(&message);
        Self { message, fault }
    }

    #[must_use]
    pub fn requires_coder_session_teardown(&self) -> bool {
        match self.fault {
            AgentFault::SessionDead | AgentFault::CursorBusy | AgentFault::StaleAuth => true,
            AgentFault::Http2Transport => !crate::agent_process::test_no_real_agent_enabled(),
            AgentFault::Ordinary
            | AgentFault::BackendRetryLimit
            | AgentFault::OutputCap
            | AgentFault::NonRetryable
            | AgentFault::SessionNewInternal => false,
        }
    }
}


#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct AuthError(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentIoOptions {
    Silent,
    Tee { emit_stdout_markdown: bool },
}

impl AgentIoOptions {
    #[must_use]
    pub const fn tees(self) -> bool {
        matches!(self, Self::Tee { .. })
    }

    #[must_use]
    pub const fn emit_stdout_markdown(self) -> bool {
        matches!(
            self,
            Self::Tee {
                emit_stdout_markdown: true
            }
        )
    }
}

#[cfg(test)]
#[test]
fn agent_error_display_roundtrip() {
    let err = AgentError::classified("e");
    assert_eq!(err.to_string(), "e");
    assert_eq!(format!("{err}"), "e");
    assert_eq!(err.fault, AgentFault::Ordinary);
    let _: &dyn std::error::Error = &err;
    let dead = AgentError::session_dead("bridge write: broken");
    assert_eq!(dead.fault, AgentFault::SessionDead);
    assert!(dead.requires_coder_session_teardown());
}

#[cfg(test)]
#[test]
fn auth_error_display_roundtrip() {
    let _ = AuthError;
    let err = AuthError("a".into());
    assert_eq!(err.to_string(), "a");
    assert_eq!(format!("{err}"), "a");
    let _: &dyn std::error::Error = &err;
}

#[cfg(test)]
#[test]
fn agent_io_options_modes() {
    assert!(!AgentIoOptions::Silent.tees());
    assert!(!AgentIoOptions::Silent.emit_stdout_markdown());
    let plain = AgentIoOptions::Tee {
        emit_stdout_markdown: false,
    };
    assert!(plain.tees() && !plain.emit_stdout_markdown());
    let styled = AgentIoOptions::Tee {
        emit_stdout_markdown: true,
    };
    assert!(styled.tees() && styled.emit_stdout_markdown());
}
