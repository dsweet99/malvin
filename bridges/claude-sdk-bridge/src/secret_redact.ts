import type { HookCallback, Options } from "@anthropic-ai/claude-agent-sdk";

// Agents inherit malvin's environment, and the operator's shell exports API keys. When an agent
// prints its environment or reads the file that sets those variables (`cat ~/set_up_env`), the key
// values land in the tool result, which is sent to the model provider and stored in the transcript.
// This module replaces those values in every tool result before the model sees it. Commands that
// use the variables still work, because the shell expands them; only displayed output changes.
// See pws.md (PWS-8) for the incidents.

const SECRET_NAME = /(API_?KEY|TOKEN|SECRET|PASSWORD|PASSWD|CREDENTIAL|PRIVATE_KEY)/i;
const MIN_SECRET_LENGTH = 12;

export interface Secret {
  name: string;
  value: string;
}

export function secretsFromEnv(env: NodeJS.ProcessEnv): Secret[] {
  const secrets: Secret[] = [];
  const seen = new Set<string>();
  for (const [name, value] of Object.entries(env)) {
    if (!value || !SECRET_NAME.test(name)) continue;
    if (value.length < MIN_SECRET_LENGTH || /\s/.test(value) || seen.has(value)) continue;
    seen.add(value);
    secrets.push({ name, value });
  }
  // Longest first, so a secret that contains another is replaced whole.
  return secrets.sort((a, b) => b.value.length - a.value.length);
}

function redactString(text: string, secrets: readonly Secret[]): string {
  let out = text;
  for (const { name, value } of secrets) {
    if (out.includes(value)) out = out.split(value).join(`[REDACTED:${name}]`);
  }
  return out;
}

export function redactValue(value: unknown, secrets: readonly Secret[]): unknown {
  if (typeof value === "string") return redactString(value, secrets);
  if (Array.isArray(value)) return value.map((item) => redactValue(item, secrets));
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, redactValue(v, secrets)]));
  }
  return value;
}

function containsSecret(value: unknown, secrets: readonly Secret[]): boolean {
  if (secrets.length === 0) return false;
  const text = typeof value === "string" ? value : JSON.stringify(value) ?? "";
  return secrets.some(({ value: secret }) => text.includes(secret));
}

export function redactionHook(secrets: readonly Secret[]): HookCallback {
  return async (input) => {
    if (input.hook_event_name !== "PostToolUse") return {};
    if (!containsSecret(input.tool_response, secrets)) return {};
    return {
      hookSpecificOutput: {
        hookEventName: "PostToolUse",
        updatedToolOutput: redactValue(input.tool_response, secrets),
      },
    };
  };
}

export function withSecretRedaction(options: Options, env: NodeJS.ProcessEnv = process.env): Options {
  const secrets = secretsFromEnv(env);
  if (secrets.length === 0) return options;
  const hooks = options.hooks ?? {};
  return {
    ...options,
    hooks: { ...hooks, PostToolUse: [...(hooks.PostToolUse ?? []), { hooks: [redactionHook(secrets)] }] },
  };
}
