use super::agy_cli::map_event::{TurnState, map_agy_event};
use super::agy_cli::session::AgySession;
use crate::agent_process::AgentError;
use crate::backends::bridge_sdk::{JsonLineSession, TurnProtocol};
use crate::backends::cursor_sdk::protocol::{BridgeEvent, RunDoneStatus};

impl TurnProtocol for AgySession {
    type State = TurnState;
    const WAITING_FOR: &'static str = "agy stream-json event";

    async fn handle(
        &self,
        value: &serde_json::Value,
        state: &mut TurnState,
    ) -> Option<Result<(), AgentError>> {
        handle_line(self, value, state)
    }
}

impl AgySession {
    pub async fn send_prompt(&self, prompt: &str) -> Result<(), AgentError> {
        let written = self.write_json(&user_message(prompt)).await;
        let turn = crate::backends::bridge_sdk::consume_turn(self, TurnState::default()).await;
        prefer_turn_error(written, turn)
    }
}

pub(crate) fn prefer_turn_error(
    written: Result<(), AgentError>,
    turn: Result<(), AgentError>,
) -> Result<(), AgentError> {
    match (written, turn) {
        (Err(_), Err(turn_error)) => Err(turn_error),
        (written, turn) => written.and(turn),
    }
}

pub(crate) fn user_message(prompt: &str) -> serde_json::Value {
    serde_json::json!({"event": "user", "message": {"content": prompt}})
}

fn handle_line(
    session: &AgySession,
    value: &serde_json::Value,
    state: &mut TurnState,
) -> Option<Result<(), AgentError>> {
    for ev in map_agy_event(value, state) {
        if let BridgeEvent::Step { .. } = ev {
            crate::backends::bridge_sdk::note_sdk_step(session.timing.as_ref());
        }
        crate::backends::bridge_sdk::handle_stream_event(session, &ev);
    }
    state.end.is_some().then(|| finish_turn(session, state))
}

pub(crate) fn finish_turn(session: &AgySession, state: &mut TurnState) -> Result<(), AgentError> {
    if let Some(usage) = state.usage.take() {
        let mut total = session
            .usage_total
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.usage = Some(super::agy_cli_map_event_usage::per_turn_usage(
            &mut total,
            &usage,
            state.usage_is_session_total,
        ));
    }
    let ev = run_done_event(state);
    if let BridgeEvent::RunDone { result, usage, .. } = &ev {
        *session
            .last_response
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            result.clone().unwrap_or_default();
        if let Some(text) = result {
            crate::backends::bridge_sdk::feed_do_dm_run_result(text);
        }
        if let Some(usage) = usage {
            crate::backends::bridge_sdk::record_sdk_usage(session.timing.as_ref(), usage);
        }
    }
    crate::backends::bridge_sdk::handle_stream_event(session, &ev);
    match ev {
        BridgeEvent::RunDone {
            error: Some(error), ..
        } => Err(AgentError::classified(error)),
        _ => Ok(()),
    }
}

pub(crate) fn run_done_event(state: &mut TurnState) -> BridgeEvent {
    let end = state
        .end
        .take()
        .unwrap_or_else(|| super::agy_cli::map_event::TurnEnd {
            response: std::mem::take(&mut state.response_text),
            error: None,
        });
    BridgeEvent::RunDone {
        status: if end.error.is_some() {
            RunDoneStatus::Error
        } else {
            RunDoneStatus::Finished
        },
        result: (!end.response.is_empty()).then_some(end.response),
        usage: state.usage.take(),
        error: end.error,
        duration_ms: None,
    }
}
