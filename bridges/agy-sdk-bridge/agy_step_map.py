from __future__ import annotations

import re
from dataclasses import dataclass, field
from typing import Any

SUMMARY_MAX = 60
_SUMMARY_ARG_KEYS = ("command_line", "url", "query", "prompt", "description")
_FINAL_STATUSES = {"DONE": "complete", "ERROR": "error", "CANCELED": "error"}
_USAGE_FIELDS = (
    ("inputTokens", "prompt_token_count"),
    ("outputTokens", "candidates_token_count"),
    ("cacheReadTokens", "cached_content_token_count"),
    ("reasoningTokens", "thoughts_token_count"),
)


def enum_text(value: Any) -> str:
    return str(getattr(value, "value", value) or "")


def shorten_middle(text: str, limit: int = SUMMARY_MAX) -> str:
    flat = re.sub(r"\s+", " ", text).strip()
    if len(flat) <= limit:
        return flat
    keep = limit - 3
    return f"{flat[: (keep + 1) // 2]}...{flat[len(flat) - keep // 2 :]}"


def tool_summary(
    name: str, args: dict[str, Any], path: str | None = None, note: str = ""
) -> str:
    label = name.strip() or "tool"
    candidates = [
        args.get("command_line"),
        path,
        *(args.get(key) for key in _SUMMARY_ARG_KEYS),
        note,
    ]
    for value in candidates:
        if isinstance(value, str) and value.strip():
            return f"{label} {shorten_middle(value)}"
    return label


def usage_record(usage: Any) -> dict[str, int]:
    if usage is None:
        return {}
    record = {}
    for wire, attr in _USAGE_FIELDS:
        value = getattr(usage, attr, None)
        if isinstance(value, int):
            record[wire] = value
    return record


@dataclass
class TurnState:
    started: set[str] = field(default_factory=set)
    finished: set[str] = field(default_factory=set)
    result: str = ""
    errors: list[str] = field(default_factory=list)


def add_error(state: TurnState, text: str) -> None:
    if text and text not in state.errors:
        state.errors.append(text)


def _is_model_reply(step: Any) -> bool:
    return (
        enum_text(step.source) == "MODEL"
        and enum_text(step.target) == "TARGET_USER"
        and enum_text(step.status) != "ERROR"
    )


def _text_events(step: Any, state: TurnState) -> list[dict[str, Any]]:
    if not _is_model_reply(step):
        return []
    events: list[dict[str, Any]] = []
    if step.thinking_delta:
        events.append({"event": "thinking", "text": step.thinking_delta})
    if step.content_delta:
        events.append({"event": "assistant", "text": step.content_delta})
    if step.is_complete_response and step.depth == 0:
        state.result = step.content
    return events


def _tool_events(step: Any, state: TurnState) -> list[dict[str, Any]]:
    events: list[dict[str, Any]] = []
    phase = _FINAL_STATUSES.get(enum_text(step.status))
    for call in step.tool_calls:
        call_id = call.id or f"{step.id}:{enum_text(call.name)}"
        name = enum_text(call.name)
        base = {"event": "tool_call", "name": name, "toolCallId": call_id}
        if call_id not in state.started:
            state.started.add(call_id)
            summary = tool_summary(name, call.args, call.canonical_path, step.content)
            events.append({**base, "phase": "start", "summary": summary})
        if phase and call_id not in state.finished:
            state.finished.add(call_id)
            events.append({**base, "phase": phase})
    return events


def _note_error(step: Any, state: TurnState) -> None:
    is_root_failure = (
        enum_text(step.status) == "ERROR"
        and step.depth == 0
        and enum_text(step.type) != "TOOL_CALL"
    )
    if is_root_failure:
        add_error(state, step.error)


def map_step(step: Any, state: TurnState) -> list[dict[str, Any]]:
    if enum_text(step.source) == "USER":
        return []
    _note_error(step, state)
    return _text_events(step, state) + _tool_events(step, state)


def run_done(
    state: TurnState, usage: dict[str, int], duration_ms: int, cancelled: bool = False
) -> dict[str, Any]:
    if cancelled:
        status = "cancelled"
    elif state.errors:
        status = "error"
    else:
        status = "finished"
    event: dict[str, Any] = {
        "event": "run_done",
        "status": status,
        "result": state.result,
        "usage": usage,
        "durationMs": duration_ms,
    }
    if state.errors:
        event["error"] = "\n".join(state.errors)
    return event
