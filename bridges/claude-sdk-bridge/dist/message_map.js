import { toolSummary } from "./tool_summary.js";
import { claudeUsageRecord } from "./usage.js";
const pendingTools = new Map();
const turnCalls = new Map();
export function mapMessage(message) {
    const events = [];
    mapAssistant(message, events);
    mapCallUsage(message, events);
    mapToolResults(message, events);
    if (message.type === "system" && message.subtype === "init") {
        events.push({ event: "step", kind: "initialized" });
        return events;
    }
    if (message.type !== "result")
        return events;
    turnCalls.clear();
    const status = message.subtype === "success" && !message.is_error ? "finished" : "error";
    const usage = claudeUsageRecord(message.usage);
    const result = message.subtype === "success" ? message.result : message.errors.join("\n");
    events.push({ event: "usage", usage });
    events.push({
        event: "run_done",
        status,
        result,
        usage,
        error: message.is_error ? result : undefined,
        durationMs: message.duration_ms,
    });
    return events;
}
function mapAssistant(message, events) {
    if (message.type !== "assistant")
        return;
    for (const block of message.message.content) {
        if (block.type === "text" && block.text)
            events.push({ event: "assistant", text: block.text });
        if (block.type === "thinking" && block.thinking)
            events.push({ event: "thinking", text: block.thinking });
        if (block.type === "tool_use") {
            const summary = toolSummary(block.name, block.input);
            pendingTools.set(block.id, { name: block.name, summary });
            events.push({ event: "tool_call", phase: "start", name: block.name, toolCallId: block.id, summary, input: block.input });
        }
    }
}
function mapCallUsage(message, events) {
    if (message.type !== "assistant")
        return;
    const { id, usage } = message.message;
    if (!id || !usage || typeof usage !== "object")
        return;
    turnCalls.set(id, claudeUsageRecord(usage));
    events.push({ event: "usage", usage: sumUsage(turnCalls.values()) });
}
function sumUsage(records) {
    const total = {};
    for (const record of records) {
        for (const [key, value] of Object.entries(record))
            total[key] = (total[key] ?? 0) + value;
    }
    return total;
}
function mapToolResults(message, events) {
    if (message.type !== "user" || !Array.isArray(message.message.content))
        return;
    for (const block of message.message.content) {
        if (block.type !== "tool_result")
            continue;
        const known = pendingTools.get(block.tool_use_id);
        pendingTools.delete(block.tool_use_id);
        events.push({
            event: "tool_call",
            phase: block.is_error ? "error" : "complete",
            toolCallId: block.tool_use_id,
            output: block.content,
            ...(known ? { name: known.name, summary: known.summary } : {}),
        });
    }
}
