use crate::agent_process::AgentIoOptions;
use crate::config::model_id::parse_model_id;

#[must_use]
pub fn test_io() -> AgentIoOptions {
    AgentIoOptions::Silent
}

#[must_use]
pub fn sample_cursor_model() -> crate::config::model_id::ParsedModel {
    parse_model_id("cursor:auto").expect("model")
}
