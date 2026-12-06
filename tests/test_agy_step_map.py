from __future__ import annotations

from enum import Enum
from types import SimpleNamespace

import agy_step_map as step_map


class Source(str, Enum):
    MODEL = "MODEL"
    USER = "USER"


def make_step(**fields: object) -> SimpleNamespace:
    base = {
        "id": "s1",
        "type": "TEXT_RESPONSE",
        "source": Source.MODEL,
        "target": "TARGET_USER",
        "status": "ACTIVE",
        "content": "",
        "content_delta": "",
        "thinking_delta": "",
        "tool_calls": [],
        "error": "",
        "is_complete_response": False,
        "depth": 0,
    }
    base.update(fields)
    return SimpleNamespace(**base)


def make_call(call_id: str | None, **args: object) -> SimpleNamespace:
    return SimpleNamespace(
        id=call_id, name="run_command", args=args, canonical_path=None
    )


def test_text_and_thinking_deltas_stream_and_final_reply_is_kept() -> None:
    state = step_map.TurnState()
    first = make_step(thinking_delta="hmm", content_delta="po")
    assert step_map.map_step(first, state) == [
        {"event": "thinking", "text": "hmm"},
        {"event": "assistant", "text": "po"},
    ]
    done = make_step(
        status="DONE", content="pong", content_delta="ng", is_complete_response=True
    )
    assert step_map.map_step(done, state) == [{"event": "assistant", "text": "ng"}]
    assert state.result == "pong"


def test_user_echo_and_subagent_replies_do_not_set_the_result() -> None:
    state = step_map.TurnState()
    echo = make_step(source=Source.USER, content_delta="prompt")
    assert step_map.map_step(echo, state) == []
    nested = make_step(content="inner", is_complete_response=True, depth=1)
    step_map.map_step(nested, state)
    assert state.result == ""


def test_tool_call_starts_once_and_completes_once() -> None:
    state = step_map.TurnState()
    call = make_call("c1", command_line="echo hi")
    active = make_step(type="TOOL_CALL", target="TARGET_ENVIRONMENT", tool_calls=[call])
    events = step_map.map_step(active, state)
    assert events == [
        {
            "event": "tool_call",
            "name": "run_command",
            "toolCallId": "c1",
            "phase": "start",
            "summary": "run_command echo hi",
        }
    ]
    assert step_map.map_step(active, state) == []
    done = make_step(type="TOOL_CALL", status="DONE", tool_calls=[call])
    assert [e["phase"] for e in step_map.map_step(done, state)] == ["complete"]
    assert step_map.map_step(done, state) == []


def test_tool_error_marks_the_call_but_not_the_turn() -> None:
    state = step_map.TurnState()
    failed = make_step(
        type="TOOL_CALL", status="ERROR", error="boom", tool_calls=[make_call(None)]
    )
    phases = [e["phase"] for e in step_map.map_step(failed, state)]
    assert phases == ["start", "error"]
    assert state.errors == []


def test_root_model_error_fails_the_turn_once() -> None:
    state = step_map.TurnState()
    broken = make_step(status="ERROR", error="quota exceeded")
    step_map.map_step(broken, state)
    step_map.add_error(state, "quota exceeded")
    done = step_map.run_done(state, {"inputTokens": 1}, 12)
    assert done["status"] == "error"
    assert done["error"] == "quota exceeded"
    assert done["usage"] == {"inputTokens": 1}


def test_run_done_statuses() -> None:
    state = step_map.TurnState(result="ok")
    assert step_map.run_done(state, {}, 1)["status"] == "finished"
    assert "error" not in step_map.run_done(state, {}, 1)
    assert step_map.run_done(state, {}, 1, cancelled=True)["status"] == "cancelled"


def test_tool_summary_prefers_command_then_path_then_note() -> None:
    assert step_map.tool_summary("run_command", {"command_line": "ls"}) == (
        "run_command ls"
    )
    assert step_map.tool_summary("view_file", {}, "/a/b.py") == "view_file /a/b.py"
    assert step_map.tool_summary("x", {}, None, "read the docs") == "x read the docs"
    assert step_map.tool_summary(" ", {}) == "tool"


def test_shorten_middle_keeps_both_ends() -> None:
    text = "a" * 50 + "b" * 50
    short = step_map.shorten_middle(text, 20)
    assert len(short) == 20
    assert short.startswith("a") and short.endswith("b") and "..." in short
    assert step_map.shorten_middle("  x \n y ") == "x y"


def test_usage_record_maps_known_fields_only() -> None:
    usage = SimpleNamespace(
        prompt_token_count=10,
        candidates_token_count=3,
        cached_content_token_count=None,
        thoughts_token_count=2,
    )
    assert step_map.usage_record(usage) == {
        "inputTokens": 10,
        "outputTokens": 3,
        "reasoningTokens": 2,
    }
    assert step_map.usage_record(None) == {}
    assert step_map.enum_text(Source.MODEL) == "MODEL"
    assert step_map.enum_text(None) == ""
