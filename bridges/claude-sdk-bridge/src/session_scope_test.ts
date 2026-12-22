import assert from "node:assert/strict";
import test from "node:test";
import { INTERACTIVE_ONLY_TOOLS, withNonInteractiveScope } from "./session_scope.js";

test("hides interactive-only tools, skills and claude.ai connectors", () => {
  const options = withNonInteractiveScope({ cwd: "/w", model: "opus" });
  assert.equal(options.cwd, "/w");
  assert.ok(options.disallowedTools?.includes("ScheduleWakeup"));
  assert.ok(options.disallowedTools?.includes("Workflow"));
  assert.ok(!options.disallowedTools?.includes("Task"));
  assert.ok(!options.disallowedTools?.includes("SendMessage"));
  const settings = options.settings as { disableClaudeAiConnectors?: boolean; skillOverrides?: Record<string, string> };
  assert.equal(settings.disableClaudeAiConnectors, true);
  assert.equal(settings.skillOverrides?.loop, "off");
  assert.equal(settings.skillOverrides?.dataviz, undefined);
});

test("keeps caller settings and disallowed tools", () => {
  const options = withNonInteractiveScope({ disallowedTools: ["X"], settings: { fastMode: true } });
  assert.deepEqual(options.disallowedTools, ["X", ...INTERACTIVE_ONLY_TOOLS]);
  const settings = options.settings as { fastMode?: boolean; disableClaudeAiConnectors?: boolean };
  assert.equal(settings.fastMode, true);
  assert.equal(options.settingsDelivery, "initialize");
  assert.equal(settings.disableClaudeAiConnectors, true);
});
