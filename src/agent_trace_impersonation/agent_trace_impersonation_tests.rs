use super::SyntheticAgentSessionUpdate;
#[test]
fn synthetic_agent_session_update_all_has_five_variants_and_synthetic_agent_session_update_variants_exist()
 {
    {
        assert_eq!(SyntheticAgentSessionUpdate::all().len(), 5);
    }
    {
        let _ = (
            SyntheticAgentSessionUpdate::AgentMessageChunk,
            SyntheticAgentSessionUpdate::AgentThoughtChunk,
            SyntheticAgentSessionUpdate::ToolCall,
            SyntheticAgentSessionUpdate::ToolCallUpdate,
            SyntheticAgentSessionUpdate::OutRaw,
        );
    }
}
