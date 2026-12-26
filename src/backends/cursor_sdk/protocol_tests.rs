use super::protocol::{BridgeEvent, BridgeRequest, ToolIo, decode_event, encode_request};

#[test]
fn encode_create_uses_camel_case_api_key() {
    let line = encode_request(&BridgeRequest::Create {
        cwd: "/tmp".into(),
        model: "auto".into(),
        api_key: Some("k".into()),
        models_json_path: None,
    })
    .expect("encode");
    assert!(line.contains("\"apiKey\":\"k\""));
    assert!(!line.contains("noForcePolicy"));
    assert!(line.contains("\"op\":\"create\""));
}

#[test]
fn decode_tool_call_with_enriched_summary() {
    let start = decode_event(
        r#"{"event":"tool_call","phase":"start","name":"shell","summary":"Run ls -ltr","toolCallId":"t1"}"#,
    )
    .expect("decode start");
    match start {
        BridgeEvent::ToolCall {
            phase,
            name,
            summary,
            tool_call_id,
            ..
        } => {
            assert_eq!(phase, "start");
            assert_eq!(name.as_deref(), Some("shell"));
            assert_eq!(summary.as_deref(), Some("Run ls -ltr"));
            assert_eq!(tool_call_id.as_deref(), Some("t1"));
        }
        other => panic!("unexpected {other:?}"),
    }
    let err = decode_event(
        r#"{"event":"tool_call","phase":"error","name":"shell","summary":"Run false · exit 1","toolCallId":"t2"}"#,
    )
    .expect("decode error");
    match err {
        BridgeEvent::ToolCall { phase, summary, .. } => {
            assert_eq!(phase, "error");
            assert_eq!(summary.as_deref(), Some("Run false · exit 1"));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn decode_tool_call_with_and_without_tool_io() {
    let io_of = |line: &str| match decode_event(line).expect("decode") {
        BridgeEvent::ToolCall { io, .. } => io,
        other => panic!("unexpected {other:?}"),
    };
    let old_bridge = io_of(r#"{"event":"tool_call","phase":"start","name":"shell"}"#);
    assert_eq!(old_bridge, ToolIo::default());
    let io = io_of(
        r#"{"event":"tool_call","phase":"complete","input":{"a":1},"output":[],"exitCode":3,"backendTruncated":{"result":true}}"#,
    );
    assert_eq!(io.input, Some(serde_json::json!({"a": 1})));
    assert_eq!(io.output, Some(serde_json::json!([])));
    assert_eq!(io.exit_code, Some(3));
    assert_eq!(
        io.backend_truncated,
        Some(serde_json::json!({"result": true}))
    );
}
