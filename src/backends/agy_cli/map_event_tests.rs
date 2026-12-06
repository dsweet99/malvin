use serde_json::{Value, json};

use super::map_event::{TurnEnd, TurnState, map_agy_event, tool_summary};
use super::session_spawn::{agy_args, is_teardown_cancel_line};
use super::session_turn::{prefer_turn_error, run_done_event, user_message};
use crate::agent_process::AgentError;
use crate::backends::cursor_sdk::protocol::{BridgeEvent, RunDoneStatus};
use crate::config::model_id::parse_model_id;

const RECORDED_TOOL_TURN: &str = r#"{"event":"init","conversation_id":"c1","init":{"model":"gemini-4-hydrogen-low","cwd":"/tmp/p","tools":["run_command"],"permission_mode":"always-proceed"}}
{"event":"step_update","step_update":{"conversation_id":"c1","step_index":0,"state":"DONE","step_type":"user_input"}}
{"event":"step_update","step_update":{"conversation_id":"c1","step_index":1,"state":"DONE","step_type":"agent_response","duration_seconds":1.67,"usage":{"input_tokens":9861,"output_tokens":82,"thinking_tokens":39,"cache_read_tokens":0,"total_tokens":9943}}}
{"event":"step_update","step_update":{"conversation_id":"c1","step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"echo probe-ok"}}}}
{"event":"step_update","step_update":{"conversation_id":"c1","step_index":2,"state":"DONE","step_type":"tool","tool_name":"run_command","duration_seconds":0.37,"tool_info":{"name":"run_command","parameters":{"CommandLine":"echo probe-ok"},"output":"Command exited with code 0.\n\nCommand output:\nprobe-ok\r\n"}}}
{"event":"step_update","step_update":{"conversation_id":"c1","step_index":3,"state":"ACTIVE","step_type":"agent_response","text_delta":"apple"}}
{"event":"step_update","step_update":{"conversation_id":"c1","step_index":3,"state":"DONE","step_type":"agent_response","text_delta":"\n","duration_seconds":1.5,"usage":{"input_tokens":2167,"output_tokens":10,"thinking_tokens":8,"cache_read_tokens":7812,"total_tokens":2177}}}
{"event":"result","result":{"conversation_id":"c1","status":"SUCCESS","response":"apple\n","duration_seconds":3.26,"num_turns":1,"usage":{"input_tokens":12028,"output_tokens":92,"thinking_tokens":47,"cache_read_tokens":7812,"total_tokens":12120}}}"#;

fn replay(lines: &str, state: &mut TurnState) -> Vec<BridgeEvent> {
    lines
        .lines()
        .flat_map(|line| map_agy_event(&serde_json::from_str::<Value>(line).expect("json"), state))
        .collect()
}

fn tool_phases(events: &[BridgeEvent]) -> Vec<(String, Option<String>)> {
    events
        .iter()
        .filter_map(|ev| match ev {
            BridgeEvent::ToolCall { phase, summary, .. } => Some((phase.clone(), summary.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn recorded_tool_turn_maps_text_tools_usage_and_result() {
    let mut state = TurnState::default();
    let events = replay(RECORDED_TOOL_TURN, &mut state);
    let text: String = events
        .iter()
        .filter_map(|ev| match ev {
            BridgeEvent::Assistant { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "apple\n");
    let summary = Some("run_command echo probe-ok".to_string());
    assert_eq!(
        tool_phases(&events),
        [("start".to_string(), summary.clone()), ("complete".to_string(), summary)]
    );
    let BridgeEvent::RunDone { status, result, usage, error, .. } = run_done_event(&mut state)
    else {
        panic!("run_done");
    };
    assert_eq!(status, RunDoneStatus::Finished);
    assert_eq!(result.as_deref(), Some("apple\n"));
    assert_eq!(error, None);
    assert_eq!(
        usage,
        Some(json!({"inputTokens": 12028, "outputTokens": 92, "reasoningTokens": 47, "cacheReadTokens": 7812}))
    );
}

#[test]
fn failed_tool_and_failed_result_report_errors() {
    let mut state = TurnState::default();
    let done_only = json!({"event":"step_update","step_update":{"step_index":5,"state":"DONE","step_type":"tool","tool_name":"view_file","tool_info":{"name":"view_file","parameters":{"AbsolutePath":"/nope"},"error":{"type":"x","message":"no such file"}}}});
    let events = map_agy_event(&done_only, &mut state);
    assert_eq!(tool_phases(&events).len(), 2);
    assert!(matches!(&events[1], BridgeEvent::ToolCall { phase, error: Some(e), .. } if phase == "error" && e == "no such file"));
    let failed = json!({"event":"result","result":{"status":"ERROR","response":"","error":"authentication failed or timed out"}});
    assert!(map_agy_event(&failed, &mut state).is_empty());
    assert_eq!(
        state.end,
        Some(TurnEnd {
            response: String::new(),
            error: Some("agy turn ended with status ERROR: authentication failed or timed out".into()),
        })
    );
    let BridgeEvent::RunDone { status, result, .. } = run_done_event(&mut state) else {
        panic!("run_done");
    };
    assert_eq!((status, result), (RunDoneStatus::Error, None));
}

#[test]
fn live_tool_error_state_emits_tool_error_phase() {
    // Live agy ends failed tools with state ERROR (not DONE) plus tool_info.error.
    // Fixtures that only cover DONE+error miss this shape; peers still surface tool errors.
    let mut state = TurnState::default();
    let active = json!({
        "event": "step_update",
        "step_update": {
            "step_index": 2,
            "state": "ACTIVE",
            "step_type": "tool",
            "tool_name": "read_file",
            "tool_info": {
                "name": "read_file",
                "parameters": {"Path": "/definitely/does/not/exist_agy_qa_404.txt"}
            }
        }
    });
    let errored = json!({
        "event": "step_update",
        "step_update": {
            "step_index": 2,
            "state": "ERROR",
            "step_type": "tool",
            "tool_name": "read_file",
            "duration_seconds": 0.525164,
            "tool_info": {
                "name": "read_file",
                "parameters": {"Path": "/definitely/does/not/exist_agy_qa_404.txt"},
                "error": {"type": "TOOL_ERROR", "message": "file does not exist"}
            }
        }
    });
    let start = map_agy_event(&active, &mut state);
    assert_eq!(
        tool_phases(&start),
        [(
            "start".into(),
            Some("read_file /definitely/does/not/exist_agy_qa_404.txt".into())
        )]
    );
    let end = map_agy_event(&errored, &mut state);
    assert!(
        matches!(
            &end[0],
            BridgeEvent::ToolCall {
                phase,
                error: Some(message),
                summary: Some(summary),
                ..
            } if phase == "error"
                && message == "file does not exist"
                && summary.contains("/definitely/does/not/exist_agy_qa_404.txt")
        ),
        "{end:?}"
    );
    assert!(
        matches!(&end[1], BridgeEvent::Step { kind: Some(kind) } if kind == "tool"),
        "finished ERROR tools must still count as a step: {end:?}"
    );
}

#[test]
fn tool_summary_uses_the_first_known_parameter() {
    let params = json!({"Query": "needle", "SearchPath": "/src\n  tree"});
    assert_eq!(tool_summary(Some("grep_search"), Some(&params)), "grep_search /src tree");
    assert_eq!(tool_summary(None, None), "tool");
    assert_eq!(tool_summary(Some("list_permissions"), Some(&json!({}))), "list_permissions");
}

#[test]
fn tool_summary_includes_live_path_parameter() {
    // Live agy stream-json uses PascalCase `Path` for read_file/write_file (not AbsolutePath).
    // Pi/other backends include path args in tool summaries; agy must too.
    assert_eq!(
        tool_summary(Some("read_file"), Some(&json!({"Path": "/tmp/nosuch.txt"}))),
        "read_file /tmp/nosuch.txt"
    );
    assert_eq!(
        tool_summary(Some("write_file"), Some(&json!({"Path": "/tmp/hello.txt", "Contents": "hi"}))),
        "write_file /tmp/hello.txt"
    );
}

#[test]
fn tool_summary_includes_live_search_web_query() {
    // Live agy search_web emits lowercase `query` (not PascalCase `Query`).
    // Pi search summaries include query/pattern; agy must too.
    assert_eq!(
        tool_summary(Some("search_web"), Some(&json!({"query": "malvin cli"}))),
        "search_web malvin cli"
    );
    assert_eq!(
        tool_summary(Some("search_web"), Some(&json!({"Query": "malvin cli"}))),
        "search_web malvin cli"
    );
}

#[test]
fn tool_summary_includes_live_manage_task_action() {
    // Live agy manage_task emits PascalCase `Action` (e.g. list/create).
    // Pi falls back to compact JSON when known keys miss; agy must not drop Action.
    assert_eq!(
        tool_summary(Some("manage_task"), Some(&json!({"Action": "list"}))),
        "manage_task list"
    );
    assert_eq!(
        tool_summary(Some("manage_task"), Some(&json!({"action": "create"}))),
        "manage_task create"
    );
}

#[test]
fn tool_summary_falls_back_for_non_allowlisted_args() {
    // Live schedule may emit DurationSeconds (number) without a Prompt.
    // Allowlist-only matching would yield a bare tool name; peers still show args.
    assert_eq!(
        tool_summary(Some("schedule"), Some(&json!({"DurationSeconds": 60}))),
        "schedule {\"DurationSeconds\":60}"
    );
    assert_eq!(
        tool_summary(
            Some("schedule"),
            Some(&json!({"DurationSeconds": 60, "Prompt": "ping later"}))
        ),
        "schedule ping later"
    );
}

#[test]
fn spawn_args_and_stdin_message_follow_the_headless_protocol() {
    let model = parse_model_id("agy:gemini-4-hydrogen[effort=high]").expect("model");
    let argv = agy_args(&model);
    let at = argv.iter().position(|a| a == "--model").expect("--model");
    assert_eq!(argv[at + 1], "gemini-4-hydrogen");
    let at = argv.iter().position(|a| a == "--effort").expect("--effort");
    assert_eq!(argv[at + 1], "high");
    assert!(argv.iter().any(|a| a == "--dangerously-skip-permissions"));
    let bare = agy_args(&parse_model_id("agy:gemini-4-hydrogen-low").expect("bare"));
    assert!(!bare.iter().any(|a| a == "--effort"));
    assert!(is_teardown_cancel_line("error: stream input cancelled: context canceled\n"));
    assert!(!is_teardown_cancel_line("error: authentication failed or timed out"));
    assert_eq!(
        user_message("hi"),
        json!({"event": "user", "message": {"content": "hi"}})
    );
}

#[test]
fn model_listing_groups_effort_variants() {
    let body = "gemini-4-hydrogen-high\tGemini 4 Hydrogen (High)\n\
                gemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)\n\
                gemini-pro-orchestrator\tOrchestrator (Carbon)\n\
                not a row\n";
    let rows: Vec<_> = crate::config::agy_model_caps::parse_agy_model_caps(body)
        .iter()
        .map(crate::config::agy_model_caps::AgyModelCaps::display_row)
        .collect();
    assert_eq!(
        rows,
        [
            ("gemini-4-hydrogen".to_string(), "Gemini 4 Hydrogen effort=low|high".to_string()),
            ("gemini-pro-orchestrator".to_string(), "Orchestrator (Carbon)".to_string()),
        ]
    );
}

#[test]
fn startup_rejection_reports_the_agy_result_instead_of_the_broken_pipe() {
    let pipe = || Err(AgentError("agy write: Broken pipe".into()));
    let rejected = Err(AgentError("agy turn ended with status ERROR: invalid model selection".into()));
    let err = prefer_turn_error(pipe(), rejected).expect_err("rejected");
    assert!(err.message.contains("invalid model selection"), "{}", err.message);
    let err = prefer_turn_error(pipe(), Ok(())).expect_err("pipe");
    assert!(err.message.contains("Broken pipe"), "{}", err.message);
    assert!(prefer_turn_error(Ok(()), Ok(())).is_ok());
}
