#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntheticAgentSessionUpdate {
    AgentMessageChunk,
    AgentThoughtChunk,
    ToolCall,
    ToolCallUpdate,
    OutRaw,
}

impl SyntheticAgentSessionUpdate {
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::AgentMessageChunk,
            Self::AgentThoughtChunk,
            Self::ToolCall,
            Self::ToolCallUpdate,
            Self::OutRaw,
        ]
    }
}

#[cfg(test)]
#[path = "agent_trace_impersonation_tests.rs"]
mod agent_trace_impersonation_tests;
