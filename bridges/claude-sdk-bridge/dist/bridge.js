import "./parent_death.js";
import * as readline from "node:readline";
import { query } from "@anthropic-ai/claude-agent-sdk";
import { emit, parseRequest } from "./protocol.js";
import { mapMessage } from "./message_map.js";
import { withNonInteractiveScope } from "./session_scope.js";
import { withSecretRedaction } from "./secret_redact.js";
class PromptQueue {
    #entries = [];
    #waiter;
    #closed = false;
    push(prompt) {
        if (this.#closed)
            throw new Error("bridge is closed");
        this.#entries.push(prompt);
        this.#waiter?.();
        this.#waiter = undefined;
    }
    close() {
        this.#closed = true;
        this.#waiter?.();
        this.#waiter = undefined;
    }
    async *[Symbol.asyncIterator]() {
        for (;;) {
            const prompt = this.#entries.shift();
            if (prompt) {
                yield { type: "user", message: { role: "user", content: prompt }, parent_tool_use_id: null };
                continue;
            }
            if (this.#closed)
                return;
            await new Promise((resolve) => { this.#waiter = resolve; });
        }
    }
}
let queue;
let activeQuery;
let closing = false;
function optionsFromBoot(request) {
    const options = {
        cwd: request.cwd,
        model: request.model,
        permissionMode: "bypassPermissions",
        allowDangerouslySkipPermissions: true,
    };
    const effort = process.env.MALVIN_CLAUDE_EFFORT;
    if (effort)
        options.effort = effort;
    const fast = process.env.MALVIN_CLAUDE_FAST;
    if (fast)
        options.settings = { fastMode: fast === "true" };
    if (request.op === "resume")
        options.resume = request.agentId;
    return withSecretRedaction(withNonInteractiveScope(options));
}
function start(request) {
    if (activeQuery) {
        emit({ event: "fatal", message: "agent already created", retryable: false });
        return;
    }
    queue = new PromptQueue();
    activeQuery = query({ prompt: queue, options: optionsFromBoot(request) });
    void consume(activeQuery);
    emit({ event: "ok" });
}
async function consume(session) {
    try {
        for await (const message of session) {
            for (const event of mapMessage(message))
                emit(event);
        }
    }
    catch (error) {
        if (!closing)
            emit({ event: "fatal", message: errorMessage(error), retryable: false });
    }
}
function errorMessage(error) {
    return error instanceof Error ? error.message : String(error);
}
function dispatch(request) {
    switch (request.op) {
        case "create":
        case "resume":
            start(request);
            return;
        case "send":
            if (!queue)
                emit({ event: "fatal", message: "create before send", retryable: false });
            else
                queue.push(request.prompt);
            return;
        case "cancel":
            void activeQuery?.interrupt();
            return;
        case "close":
            closing = true;
            queue?.close();
            activeQuery?.close();
            return;
    }
}
const lines = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
lines.on("line", (line) => {
    try {
        dispatch(parseRequest(line));
    }
    catch (error) {
        emit({ event: "fatal", message: errorMessage(error), retryable: false });
    }
});
lines.on("close", () => dispatch({ op: "close" }));
