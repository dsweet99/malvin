from __future__ import annotations

import asyncio
import io
import json
from types import SimpleNamespace
from typing import Self

import agy_bridge as bridge


def record(kind: str):
    def build(**fields: object) -> SimpleNamespace:
        return SimpleNamespace(kind=kind, **fields)

    return build


class FakeConversation:
    def __init__(self, steps: list[SimpleNamespace], fail: Exception | None = None):
        self.steps = steps
        self.fail = fail
        self.sent: list[str] = []
        self.cancelled = False
        self.last_turn_usage = SimpleNamespace(
            prompt_token_count=4, candidates_token_count=2
        )

    async def send(self, prompt: str) -> None:
        self.sent.append(prompt)
        if self.fail:
            raise self.fail

    async def receive_steps(self):
        for step in self.steps:
            yield step

    async def cancel(self) -> None:
        self.cancelled = True


class FakeAgent:
    def __init__(self, config: SimpleNamespace, conversation: FakeConversation):
        self.config = config
        self.conversation = conversation

    async def __aenter__(self) -> Self:
        return self

    async def __aexit__(self, *exc: object) -> None:
        return None


def fake_sdk(conversation: FakeConversation) -> SimpleNamespace:
    return SimpleNamespace(
        GeminiModelOptions=record("options"),
        VertexEndpoint=record("vertex"),
        GeminiAPIEndpoint=record("gemini"),
        ModelTarget=record("target"),
        LocalAgentConfig=record("config"),
        policy=SimpleNamespace(allow_all=lambda: "allow_all"),
        models=SimpleNamespace(
            DEFAULT_IMAGE_GENERATION_MODEL="img",
            ModelType=SimpleNamespace(IMAGE="IMAGE"),
        ),
        Agent=lambda config: FakeAgent(config, conversation),
    )


def reply_step() -> SimpleNamespace:
    return SimpleNamespace(
        id="s",
        type="TEXT_RESPONSE",
        source="MODEL",
        target="TARGET_USER",
        status="DONE",
        content="pong",
        content_delta="pong",
        thinking_delta="",
        tool_calls=[],
        error="",
        is_complete_response=True,
        depth=0,
    )


def events(out: io.StringIO) -> list[dict]:
    return [json.loads(line) for line in out.getvalue().splitlines()]


def new_session(conversation: FakeConversation) -> bridge.Session:
    return bridge.Session(sdk=fake_sdk(conversation), out=io.StringIO())


def test_create_send_streams_a_finished_turn(tmp_path, monkeypatch) -> None:
    monkeypatch.chdir(tmp_path)
    conversation = FakeConversation([reply_step()])
    session = new_session(conversation)

    async def scenario() -> None:
        create = {"op": "create", "cwd": str(tmp_path), "model": "gemini-x"}
        assert await bridge.dispatch(session, create)
        assert await bridge.dispatch(session, {"op": "send", "prompt": "ping"})
        await session.task
        assert not await bridge.dispatch(session, {"op": "close"})
        await bridge.shutdown(session)

    asyncio.run(scenario())
    out = events(session.out)
    assert [e["event"] for e in out] == ["ok", "assistant", "usage", "run_done"]
    assert out[-1]["status"] == "finished"
    assert out[-1]["result"] == "pong"
    assert out[2]["usage"] == {"inputTokens": 4, "outputTokens": 2}
    assert conversation.sent == ["ping"]
    text_model = session.agent.config.models[0]
    assert text_model.name == "gemini-x"


def test_send_failure_becomes_an_error_turn() -> None:
    conversation = FakeConversation([], fail=RuntimeError("API key not valid"))
    session = new_session(conversation)

    async def scenario() -> None:
        await bridge.dispatch(session, {"op": "create", "model": "m"})
        await bridge.dispatch(session, {"op": "send", "prompt": "x"})
        await session.task

    asyncio.run(scenario())
    done = events(session.out)[-1]
    assert done["status"] == "error"
    assert "API key not valid" in done["error"]


def test_protocol_misuse_is_reported_as_fatal() -> None:
    session = new_session(FakeConversation([]))

    async def scenario() -> None:
        await bridge.dispatch(session, {"op": "send", "prompt": "early"})
        await bridge.dispatch(session, {"op": "bogus"})
        await bridge.dispatch(session, {"op": "cancel"})
        await bridge.dispatch(session, {"op": "create", "model": "m"})
        await bridge.dispatch(session, {"op": "create", "model": "m"})

    asyncio.run(scenario())
    messages = [e.get("message") for e in events(session.out)]
    assert messages == [
        "create before send",
        "unknown bridge op: 'bogus'",
        None,
        "agent already created",
    ]


def test_agent_start_failure_is_fatal() -> None:
    session = new_session(FakeConversation([]))

    def refuse(config: SimpleNamespace) -> FakeAgent:
        raise ValueError("A Gemini API key is required.")

    session.sdk.Agent = refuse
    asyncio.run(bridge.start(session, {"op": "create", "model": "m"}))
    (only,) = events(session.out)
    assert only["event"] == "fatal"
    assert "Gemini API key" in only["message"]


def test_cancel_marks_the_running_turn_cancelled() -> None:
    gate = asyncio.Event

    class SlowConversation(FakeConversation):
        async def receive_steps(self):
            await self.release.wait()
            for step in self.steps:
                yield step

    conversation = SlowConversation([])
    session = new_session(conversation)

    async def scenario() -> None:
        conversation.release = gate()
        await bridge.dispatch(session, {"op": "create", "model": "m"})
        await bridge.dispatch(session, {"op": "send", "prompt": "slow"})
        await asyncio.sleep(0)
        await bridge.dispatch(session, {"op": "cancel"})
        conversation.release.set()
        await session.task

    asyncio.run(scenario())
    assert conversation.cancelled
    assert events(session.out)[-1]["status"] == "cancelled"


def test_serve_reads_lines_until_close() -> None:
    session = new_session(FakeConversation([reply_step()]))

    async def scenario() -> None:
        reader = asyncio.StreamReader()
        for line in (b'{"op":"create","model":"m"}', b"", b"not json", b'{"x":1}'):
            reader.feed_data(line + b"\n")
        reader.feed_data(b'{"op":"close"}\n{"op":"send","prompt":"late"}\n')
        reader.feed_eof()
        await bridge.serve(session, reader)

    asyncio.run(scenario())
    out = events(session.out)
    assert out[0] == {"event": "ok"}
    assert [e["event"] for e in out[1:]] == ["fatal", "fatal"]
    assert "missing op" in out[2]["message"]


def test_endpoint_follows_environment() -> None:
    sdk = fake_sdk(FakeConversation([]))
    gemini = bridge.model_endpoint(
        sdk, {"GOOGLE_API_KEY": "g", bridge.THINKING_ENV: "high"}
    )
    assert gemini.kind == "gemini"
    assert gemini.api_key == "g"
    assert gemini.options.thinking_level == "high"
    vertex = bridge.model_endpoint(
        sdk,
        {"GOOGLE_GENAI_USE_VERTEXAI": "true", "GOOGLE_CLOUD_PROJECT": "p"},
    )
    assert (vertex.kind, vertex.project, vertex.api_key) == ("vertex", "p", None)
    assert vertex.options is None
    proxied = bridge.model_endpoint(
        sdk, {"GOOGLE_GENAI_USE_VERTEXAI": "1", bridge.BASE_URL_ENV: "http://x"}
    )
    assert (proxied.kind, proxied.base_url) == ("gemini", "http://x")


def test_env_helpers_and_request_parsing() -> None:
    assert bridge.env_api_key({"GEMINI_API_KEY": "a", "GOOGLE_API_KEY": "b"}) == "a"
    assert bridge.env_api_key({"GEMINI_API_KEY": ""}) is None
    assert bridge.vertex_requested({"GOOGLE_GENAI_USE_ENTERPRISE": "TRUE"})
    assert not bridge.vertex_requested({})
    assert bridge.parse_request(b'{"op":"close"}') == {"op": "close"}
    errors = SimpleNamespace(AntigravityConnectionError=ConnectionError)
    assert ConnectionError in bridge.sdk_failures(errors)
    assert bridge.sdk_failures(SimpleNamespace()) == bridge.GENERIC_FAILURES


def test_process_level_helpers_exist() -> None:
    _ = (bridge.protocol_stream, bridge.stdin_reader, bridge.watch_parent, bridge.main)
    assert bridge.PARENT_POLL_SECONDS > 0
