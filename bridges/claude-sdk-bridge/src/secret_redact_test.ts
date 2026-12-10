import assert from "node:assert/strict";
import test from "node:test";
import type { HookInput } from "@anthropic-ai/claude-agent-sdk";
import { redactionHook, redactValue, secretsFromEnv, withSecretRedaction } from "./secret_redact.js";

const KEY = "sk-test-0123456789abcdef";
const env = { OPENAI_API_KEY: KEY, GH_TOKEN: "ghp_ABCDEFGHIJKLMNOP", SHORT_TOKEN: "abc", HOME: "/home/x", SSH_AUTH_SOCK: "/run/user/1/ssh-agent.sock" };

test("collects only long values of secret-named variables", () => {
  const names = secretsFromEnv(env).map((s) => s.name).sort();
  assert.deepEqual(names, ["GH_TOKEN", "OPENAI_API_KEY"]);
});

test("redacts nested strings and keeps the shape", () => {
  const secrets = secretsFromEnv(env);
  const out = redactValue({ stdout: `OPENAI_API_KEY=${KEY}\n`, n: 3, list: [KEY, "ok"] }, secrets);
  assert.deepEqual(out, { stdout: "OPENAI_API_KEY=[REDACTED:OPENAI_API_KEY]\n", n: 3, list: ["[REDACTED:OPENAI_API_KEY]", "ok"] });
});

test("replaces a longer secret whole when it contains a shorter one", () => {
  const secrets = secretsFromEnv({ A_TOKEN: "abcdefghijklmnop", B_TOKEN: "abcdefghijklmnop-and-more" });
  assert.equal(redactValue("x abcdefghijklmnop-and-more y", secrets), "x [REDACTED:B_TOKEN] y");
});

function postToolUse(response: unknown): HookInput {
  return { hook_event_name: "PostToolUse", tool_name: "Bash", tool_input: {}, tool_response: response, tool_use_id: "t1", session_id: "s", transcript_path: "/t", cwd: "/w" } as HookInput;
}

test("hook rewrites tool output only when it holds a secret", async () => {
  const hook = redactionHook(secretsFromEnv(env));
  const signal = new AbortController().signal;
  assert.deepEqual(await hook(postToolUse({ stdout: "clean" }), "t1", { signal }), {});
  const hit = await hook(postToolUse({ stdout: KEY }), "t1", { signal });
  assert.deepEqual(hit, { hookSpecificOutput: { hookEventName: "PostToolUse", updatedToolOutput: { stdout: "[REDACTED:OPENAI_API_KEY]" } } });
});

test("adds a PostToolUse hook and keeps existing hooks", () => {
  const existing = { hooks: [async () => ({})] };
  const options = withSecretRedaction({ cwd: "/w", hooks: { PostToolUse: [existing] } }, env);
  assert.equal(options.cwd, "/w");
  assert.equal(options.hooks?.PostToolUse?.length, 2);
  assert.equal(options.hooks?.PostToolUse?.[0], existing);
  assert.deepEqual(withSecretRedaction({ cwd: "/w" }, { HOME: "/h" }), { cwd: "/w" });
});
