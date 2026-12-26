use super::map_event::map_npm_pi_event;
use super::session_turn::TurnState;
use crate::backends::cursor_sdk::protocol::BridgeEvent;

#[test]
fn maps_text_and_thinking_deltas() {
    let mut state = TurnState::default();
    let text = serde_json::json!({
        "type": "message_update",
        "assistantMessageEvent": {"type": "text_delta", "delta": "Hi"}
    });
    let evs = map_npm_pi_event(&text, &mut state);
    assert_eq!(evs.len(), 1);
    assert_eq!(state.response_text, "Hi");
    let think = serde_json::json!({
        "type": "message_update",
        "assistantMessageEvent": {"type": "thinking_delta", "delta": "hmm"}
    });
    assert_eq!(map_npm_pi_event(&think, &mut state).len(), 1);
}

#[test]
fn maps_tools_and_settled() {
    let mut state = TurnState::default();
    let start = serde_json::json!({
        "type": "tool_execution_start",
        "toolCallId": "t1",
        "toolName": "bash",
        "args": {"command": "ls -la"}
    });
    let evs = map_npm_pi_event(&start, &mut state);
    assert_eq!(evs.len(), 1);
    assert!(matches!(
        &evs[0],
        BridgeEvent::ToolCall { phase, name, summary, .. }
            if phase == "start"
                && name.as_deref() == Some("bash")
                && summary.as_deref() == Some("Run ls -la")
    ));
    let settled = serde_json::json!({"type": "agent_settled"});
    assert!(map_npm_pi_event(&settled, &mut state).is_empty());
    assert!(state.settled);
}

#[test]
fn maps_read_tool_like_cursor_with_path_args() {
    let mut state = TurnState::default();
    let start = serde_json::json!({
        "type": "tool_execution_start",
        "toolCallId": "t2",
        "toolName": "read",
        "args": {"path": "README.md"}
    });
    let evs = map_npm_pi_event(&start, &mut state);
    assert!(matches!(
        &evs[0],
        BridgeEvent::ToolCall { summary, .. }
            if summary.as_deref() == Some("Read README.md")
    ));
    let bare = serde_json::json!({
        "type": "tool_execution_start",
        "toolCallId": "t3",
        "toolName": "read"
    });
    let bare_evs = map_npm_pi_event(&bare, &mut state);
    assert!(matches!(
        &bare_evs[0],
        BridgeEvent::ToolCall { summary, .. }
            if summary.as_deref() == Some("Read")
                && !summary.as_deref().unwrap_or("").contains("tool")
    ));
}

#[test]
fn agent_end_fills_text_when_empty() {
    let mut state = TurnState::default();
    let end = serde_json::json!({
        "type": "agent_end",
        "messages": [{
            "role": "assistant",
            "content": [{"type": "text", "text": "done"}]
        }]
    });
    assert!(map_npm_pi_event(&end, &mut state).is_empty());
    assert_eq!(state.response_text, "done");
}

#[test]
fn usage_sums_assistant_message_ends_and_ignores_streaming_partials() {
    let mut state = TurnState::default();
    let partial = serde_json::json!({
        "type": "message_update",
        "usage": {"input": 10, "output": 8},
        "assistantMessageEvent": {"type": "text_delta", "delta": "x"}
    });
    map_npm_pi_event(&partial, &mut state);
    assert!(state.usage.is_none());
    for (output, cost) in [(99, 0.5), (56, 0.25)] {
        let end = serde_json::json!({
            "type": "message_end",
            "message": {
                "role": "assistant",
                "usage": {"input": 10, "output": output, "cacheRead": 7828, "cost": {"total": cost}}
            }
        });
        assert!(map_npm_pi_event(&end, &mut state).is_empty());
    }
    let tool = serde_json::json!({
        "type": "message_end",
        "message": {"role": "toolResult", "usage": {"output": 1000}}
    });
    map_npm_pi_event(&tool, &mut state);
    let usage = state.usage.expect("usage summed");
    assert_eq!(usage["input"], 20);
    assert_eq!(usage["output"], 155);
    assert_eq!(usage["cacheRead"], 15656);
    assert!((usage["cost"]["total"].as_f64().unwrap() - 0.75).abs() < 1e-12);
}

#[test]
fn turn_end_maps_to_one_step() {
    let mut state = TurnState::default();
    let evs = map_npm_pi_event(&serde_json::json!({"type": "turn_end"}), &mut state);
    assert!(matches!(evs.as_slice(), [BridgeEvent::Step { .. }]));
}

#[test]
fn agent_end_with_provider_error_records_turn_error() {
    let mut state = TurnState::default();
    let end = serde_json::json!({
        "type": "agent_end",
        "messages": [{
            "role": "assistant",
            "content": [],
            "stopReason": "error",
            "errorMessage": "no credits"
        }]
    });
    assert!(map_npm_pi_event(&end, &mut state).is_empty());
    let err = state.end_error.expect("provider error captured");
    assert_eq!(err.message, "pi turn failed: no credits");
}

#[test]
fn tool_events_carry_args_and_only_the_final_result() {
    let mut state = TurnState::default();
    let args = serde_json::json!({"command": "ls"});
    let result = serde_json::json!({"content": [{"type": "text", "text": "a"}], "details": {}});
    let mut io_of = |event: serde_json::Value| match map_npm_pi_event(&event, &mut state).remove(0)
    {
        BridgeEvent::ToolCall { io, .. } => (io.input, io.output),
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(
        io_of(
            serde_json::json!({"type": "tool_execution_start", "toolCallId": "t", "toolName": "bash", "args": args})
        ),
        (Some(args.clone()), None)
    );
    assert_eq!(
        io_of(
            serde_json::json!({"type": "tool_execution_update", "toolCallId": "t", "toolName": "bash", "args": args, "partialResult": result})
        ),
        (Some(args), None)
    );
    assert_eq!(
        io_of(
            serde_json::json!({"type": "tool_execution_end", "toolCallId": "t", "toolName": "bash", "result": result, "isError": false})
        ),
        (None, Some(result))
    );
}
