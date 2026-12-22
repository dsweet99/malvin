import type { Options, Settings } from "@anthropic-ai/claude-agent-sdk";

// malvin sessions are non-interactive: nobody answers a /loop wakeup, a cron job, a push
// notification, or a claude.ai connector prompt. Claude Code still lists those features in every
// request, which re-sends about 7.5k tokens of tool and skill definitions on each API call, and
// ScheduleWakeup tells the agent to end its turn because "the harness re-invokes you", which malvin
// never does. See pws.md (PWS-2) for the measurements.

export const INTERACTIVE_ONLY_TOOLS: readonly string[] = [
  "CronCreate",
  "CronDelete",
  "CronList",
  "DesignSync",
  "ListAgents",
  "PushNotification",
  "RemoteTrigger",
  "ReportFindings",
  "ScheduleWakeup",
  "Workflow",
];

export const INTERACTIVE_ONLY_SKILLS: readonly string[] = [
  "fewer-permission-prompts",
  "init",
  "keybindings-help",
  "loop",
  "plugin-authoring",
  "schedule",
  "update-config",
  "workflow-authoring",
  "anthropic-skills:built-in-browser",
  "anthropic-skills:chrome-browser",
  "anthropic-skills:computer-use",
  "anthropic-skills:docs",
  "anthropic-skills:google-workspace",
  "anthropic-skills:import-memory",
  "anthropic-skills:morning",
];

export function nonInteractiveSettings(): Settings {
  return {
    disableClaudeAiConnectors: true,
    skillOverrides: Object.fromEntries(INTERACTIVE_ONLY_SKILLS.map((name) => [name, "off" as const])),
  };
}

export function withNonInteractiveScope(options: Options): Options {
  const settings = typeof options.settings === "object" ? options.settings : {};
  return {
    ...options,
    disallowedTools: [...(options.disallowedTools ?? []), ...INTERACTIVE_ONLY_TOOLS],
    settings: { ...nonInteractiveSettings(), ...settings },
    // Send inline settings over stdin, not argv (readable by other local users).
    // The SDK (>= 0.3.355) deprecates leaving this unset and plans to make
    // "initialize" the default; the bundled Claude Code supports it.
    settingsDelivery: "initialize",
  };
}
