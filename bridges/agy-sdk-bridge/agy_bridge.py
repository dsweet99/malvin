from __future__ import annotations

import asyncio
import contextlib
import json
import os
import sys
import time
from dataclasses import dataclass, field
from typing import Any, TextIO

import agy_step_map as step_map

THINKING_ENV = "MALVIN_AGY_THINKING"
BASE_URL_ENV = "MALVIN_AGY_BASE_URL"
API_KEY_ENVS = ("GEMINI_API_KEY", "GOOGLE_API_KEY")
VERTEX_ENVS = ("GOOGLE_GENAI_USE_VERTEXAI", "GOOGLE_GENAI_USE_ENTERPRISE")
STDIN_LINE_LIMIT = 1 << 28
PARENT_POLL_SECONDS = 1.0
GENERIC_FAILURES: tuple[type[Exception], ...] = (
    RuntimeError,
    ValueError,
    OSError,
    LookupError,
    TypeError,
)
SDK_ERROR_NAMES = (
    "AntigravityConnectionError",
    "AntigravityExecutionError",
    "AntigravityValidationError",
)


def protocol_stream() -> TextIO:
    stream = os.fdopen(os.dup(1), "w", encoding="utf-8")
    os.dup2(2, 1)
    sys.stdout = sys.stderr
    return stream


@dataclass
class Session:
    sdk: Any
    out: TextIO
    stack: contextlib.AsyncExitStack = field(default_factory=contextlib.AsyncExitStack)
    turns: asyncio.Lock = field(default_factory=asyncio.Lock)
    agent: Any = None
    task: asyncio.Task | None = None
    cancel_requested: bool = False
    failures: tuple[type[Exception], ...] = GENERIC_FAILURES


def sdk_failures(sdk_types: Any) -> tuple[type[Exception], ...]:
    found = (getattr(sdk_types, name, None) for name in SDK_ERROR_NAMES)
    return GENERIC_FAILURES + tuple(kind for kind in found if isinstance(kind, type))


def emit(session: Session, event: dict[str, Any]) -> None:
    session.out.write(json.dumps(event) + "\n")
    session.out.flush()


def fatal(session: Session, message: str) -> None:
    emit(session, {"event": "fatal", "message": message, "retryable": False})


def env_api_key(env: dict[str, str]) -> str | None:
    return next((env[key] for key in API_KEY_ENVS if env.get(key)), None)


def vertex_requested(env: dict[str, str]) -> bool:
    return any(env.get(key, "").lower() in ("true", "1") for key in VERTEX_ENVS)


def model_endpoint(sdk: Any, env: dict[str, str]) -> Any:
    thinking = env.get(THINKING_ENV) or None
    options = sdk.GeminiModelOptions(thinking_level=thinking) if thinking else None
    base_url = env.get(BASE_URL_ENV) or None
    key = env_api_key(env)
    if vertex_requested(env) and not base_url:
        project = env.get("GOOGLE_CLOUD_PROJECT")
        return sdk.VertexEndpoint(
            project=project,
            location=env.get("GOOGLE_CLOUD_LOCATION"),
            api_key=None if project else key,
            options=options,
        )
    return sdk.GeminiAPIEndpoint(api_key=key, base_url=base_url, options=options)


def agent_config(sdk: Any, model: str, env: dict[str, str]) -> Any:
    endpoint = model_endpoint(sdk, env)
    image = sdk.ModelTarget(
        name=sdk.models.DEFAULT_IMAGE_GENERATION_MODEL,
        types=[sdk.models.ModelType.IMAGE],
        endpoint=endpoint,
    )
    text = sdk.ModelTarget(name=model, endpoint=endpoint)
    return sdk.LocalAgentConfig(models=[text, image], policies=[sdk.policy.allow_all()])


async def start(session: Session, request: dict[str, Any]) -> None:
    if session.agent is not None:
        fatal(session, "agent already created")
        return
    cwd = request.get("cwd")
    if cwd:
        os.chdir(cwd)
    try:
        config = agent_config(session.sdk, request.get("model") or "", dict(os.environ))
        agent = session.sdk.Agent(config)
        session.agent = await session.stack.enter_async_context(agent)
    except session.failures as error:
        fatal(session, f"antigravity agent start failed: {error}")
        return
    emit(session, {"event": "ok"})


async def stream_turn(session: Session, prompt: str, state: step_map.TurnState) -> bool:
    conversation = session.agent.conversation
    try:
        await conversation.send(prompt)
        async for step in conversation.receive_steps():
            for event in step_map.map_step(step, state):
                emit(session, event)
    except asyncio.CancelledError:
        return True
    except session.failures as error:
        step_map.add_error(state, str(error) or type(error).__name__)
    return session.cancel_requested


async def run_turn(session: Session, prompt: str) -> None:
    async with session.turns:
        session.cancel_requested = False
        state = step_map.TurnState()
        started = time.monotonic()
        cancelled = await stream_turn(session, prompt, state)
        usage = step_map.usage_record(session.agent.conversation.last_turn_usage)
        if usage:
            emit(session, {"event": "usage", "usage": usage})
        elapsed_ms = int((time.monotonic() - started) * 1000)
        emit(session, step_map.run_done(state, usage, elapsed_ms, cancelled=cancelled))


async def cancel_turn(session: Session) -> None:
    if session.agent is None or session.task is None or session.task.done():
        return
    session.cancel_requested = True
    try:
        await session.agent.conversation.cancel()
    except session.failures as error:
        print(f"agy bridge: cancel failed: {error}", file=sys.stderr)


async def dispatch(session: Session, request: dict[str, Any]) -> bool:
    op = request.get("op")
    if op in ("create", "resume"):
        await start(session, request)
    elif op == "send":
        if session.agent is None:
            fatal(session, "create before send")
        else:
            prompt = str(request.get("prompt", ""))
            session.task = asyncio.create_task(run_turn(session, prompt))
    elif op == "cancel":
        await cancel_turn(session)
    elif op == "close":
        return False
    else:
        fatal(session, f"unknown bridge op: {op!r}")
    return True


def parse_request(line: bytes) -> dict[str, Any]:
    request = json.loads(line)
    if not isinstance(request, dict) or "op" not in request:
        raise ValueError("bridge request missing op")
    return request


async def shutdown(session: Session) -> None:
    if session.task is not None and not session.task.done():
        session.task.cancel()
        with contextlib.suppress(BaseException):
            await session.task
    with contextlib.suppress(*session.failures):
        await session.stack.aclose()


async def stdin_reader() -> asyncio.StreamReader:
    reader = asyncio.StreamReader(limit=STDIN_LINE_LIMIT)
    loop = asyncio.get_running_loop()
    await loop.connect_read_pipe(
        lambda: asyncio.StreamReaderProtocol(reader), sys.stdin
    )
    return reader


async def watch_parent(parent_pid: int) -> None:
    while os.getppid() == parent_pid:
        await asyncio.sleep(PARENT_POLL_SECONDS)
    os._exit(0)


async def serve(session: Session, reader: asyncio.StreamReader) -> None:
    while line := await reader.readline():
        if not line.strip():
            continue
        try:
            keep_going = await dispatch(session, parse_request(line))
        except session.failures as error:
            fatal(session, str(error))
            continue
        if not keep_going:
            break
    await shutdown(session)


async def main() -> None:
    out = protocol_stream()
    watcher = asyncio.create_task(watch_parent(os.getppid()))
    import google.antigravity.models
    import google.antigravity.policy

    sdk = google.antigravity
    session = Session(sdk=sdk, out=out, failures=sdk_failures(sdk.types))
    await serve(session, await stdin_reader())
    watcher.cancel()


if __name__ == "__main__":
    asyncio.run(main())
