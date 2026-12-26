use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::agy_cli_map_event_summary::tool_summary;
use super::agy_cli_map_event_usage::{add_usage, usage_from_agy};
use crate::backends::cursor_sdk::protocol::{BridgeEvent, ToolIo};

const STEP_DONE: &str = "DONE";
const STEP_ERROR: &str = "ERROR";
const RESULT_SUCCESS: &str = "SUCCESS";

#[derive(Debug, Default)]
pub(crate) struct TurnState {
    pub(crate) response_text: String,
    pub(crate) usage: Option<Value>,
    pub(crate) usage_is_session_total: bool,
    started_tools: HashSet<u64>,
    open_tools: HashMap<u64, ToolStep>,
    pub(crate) end: Option<TurnEnd>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TurnEnd {
    pub(crate) response: String,
    pub(crate) error: Option<String>,
}

pub(crate) fn map_agy_event(value: &Value, state: &mut TurnState) -> Vec<BridgeEvent> {
    match value.get("event").and_then(Value::as_str) {
        Some("step_update") => value
            .get("step_update")
            .map_or_else(Vec::new, |step| map_step(step, state)),
        Some("result") => {
            if let Some(result) = value.get("result") {
                if let Some(usage) = result.get("usage") {
                    state.usage = usage_from_agy(usage);
                    state.usage_is_session_total = state.usage.is_some();
                }
                let events = close_open_tools(state, result);
                state.end = Some(turn_end(result, state));
                events
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

fn map_step(step: &Value, state: &mut TurnState) -> Vec<BridgeEvent> {
    let wire_state = step.get("state").and_then(Value::as_str).unwrap_or("");
    let finished = step_finished(wire_state);
    if finished && let Some(usage) = step.get("usage") {
        add_usage(&mut state.usage, usage);
    }
    let kind = step.get("step_type").and_then(Value::as_str).unwrap_or("");
    let mut events = match kind {
        "agent_response" => text_event(step, state),
        "tool" => tool_events(step, finished, wire_state, state),
        _ => Vec::new(),
    };
    if finished && kind != "user_input" {
        events.push(BridgeEvent::Step {
            kind: Some(kind.to_string()),
        });
    }
    events
}

fn step_finished(wire_state: &str) -> bool {
    matches!(wire_state, STEP_DONE | STEP_ERROR)
}

fn text_event(step: &Value, state: &mut TurnState) -> Vec<BridgeEvent> {
    let Some(text) = step
        .get("text_delta")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
    else {
        return Vec::new();
    };
    state.response_text.push_str(text);
    vec![BridgeEvent::Assistant {
        text: text.to_string(),
    }]
}

#[derive(Clone, Debug)]
struct ToolStep {
    index: u64,
    name: Option<String>,
    summary: String,
    io: ToolIo,
}

impl ToolStep {
    fn of(step: &Value) -> Self {
        let info = step.get("tool_info");
        let name = step
            .get("tool_name")
            .or_else(|| info.and_then(|i| i.get("name")))
            .and_then(Value::as_str)
            .map(str::to_string);
        let input = info.and_then(|i| i.get("parameters"));
        let summary = tool_summary(name.as_deref(), input);
        Self {
            index: step.get("step_index").and_then(Value::as_u64).unwrap_or(0),
            name,
            summary,
            io: ToolIo {
                input: input.cloned(),
                output: info.and_then(|i| i.get("output")).cloned(),
                ..ToolIo::default()
            },
        }
    }

    fn event(&self, phase: &str, error: Option<String>) -> BridgeEvent {
        BridgeEvent::ToolCall {
            phase: phase.into(),
            name: self.name.clone(),
            summary: Some(self.summary.clone()),
            tool_call_id: Some(format!("agy-step-{}", self.index)),
            error,
            io: self.io.clone(),
        }
    }
}

fn tool_events(
    step: &Value,
    finished: bool,
    wire_state: &str,
    state: &mut TurnState,
) -> Vec<BridgeEvent> {
    let tool = ToolStep::of(step);
    let mut events = Vec::new();
    if state.started_tools.insert(tool.index) {
        state.open_tools.insert(tool.index, tool.clone());
        events.push(tool.event("start", None));
    }
    if finished {
        state.open_tools.remove(&tool.index);
        let error = step
            .get("tool_info")
            .and_then(|i| i.get("error"))
            .map(tool_error_text)
            .or_else(|| (wire_state == STEP_ERROR).then(|| "tool failed".to_string()));
        let phase = if error.is_some() { "error" } else { "complete" };
        events.push(tool.event(phase, error));
    }
    events
}

fn close_open_tools(state: &mut TurnState, result: &Value) -> Vec<BridgeEvent> {
    let detail = result
        .get("error")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .unwrap_or("tool did not finish")
        .to_string();
    let mut open: Vec<_> = state.open_tools.drain().map(|(_, tool)| tool).collect();
    open.sort_by_key(|tool| tool.index);
    let mut events = Vec::with_capacity(open.len().saturating_mul(2));
    for tool in open {
        events.push(tool.event("error", Some(detail.clone())));
        events.push(BridgeEvent::Step {
            kind: Some("tool".to_string()),
        });
    }
    events
}

fn tool_error_text(error: &Value) -> String {
    error
        .get("message")
        .and_then(Value::as_str)
        .map_or_else(|| error.to_string(), str::to_string)
}

fn turn_end(result: &Value, state: &TurnState) -> TurnEnd {
    let status = result.get("status").and_then(Value::as_str).unwrap_or("");
    let response = result
        .get("response")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map_or_else(|| state.response_text.clone(), str::to_string);
    let error = (status != RESULT_SUCCESS).then(|| {
        let detail = result
            .get("error")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .unwrap_or("no error message");
        format!("agy turn ended with status {status}: {detail}")
    });
    TurnEnd { response, error }
}
