use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvKind {
    User,
    Provided,
    Internal,
}

#[derive(Debug, Clone, Copy)]
pub struct EnvSetting {
    pub name: &'static str,
    pub kind: EnvKind,
    pub summary: &'static str,
}

const fn user(name: &'static str, summary: &'static str) -> EnvSetting {
    EnvSetting {
        name,
        kind: EnvKind::User,
        summary,
    }
}

const fn provided(name: &'static str, summary: &'static str) -> EnvSetting {
    EnvSetting {
        name,
        kind: EnvKind::Provided,
        summary,
    }
}

const fn internal(name: &'static str, summary: &'static str) -> EnvSetting {
    EnvSetting {
        name,
        kind: EnvKind::Internal,
        summary,
    }
}

pub const ENV_SETTINGS: &[EnvSetting] = &[
    user(
        "MALVIN_AGY",
        "Path to the `agy` (Antigravity) binary; otherwise `PATH`, then `~/.local/bin/agy`.",
    ),
    user(
        "MALVIN_AGY_LIST_MODELS_TIMEOUT_MS",
        "Time limit for listing `agy:` models, in ms (default 60000).",
    ),
    user(
        "MALVIN_CLAUDE_LIST_MODELS_TIMEOUT_MS",
        "Time limit for listing `claude:` models, in ms (default 60000).",
    ),
    user(
        "MALVIN_CLAUDE_SDK_BRIDGE",
        "Path to the Claude SDK bridge script, instead of the embedded bridge.",
    ),
    user(
        "MALVIN_CODEX",
        "Path to the `codex` binary; otherwise `PATH`.",
    ),
    user(
        "MALVIN_CODEX_LIST_MODELS_TIMEOUT_MS",
        "Time limit for listing `codex:` models, in ms (default 60000).",
    ),
    user(
        "MALVIN_CODEX_OUTER_SANDBOX",
        "`1` runs Codex without its own sandbox, for use inside an outer sandbox such as a container.",
    ),
    user(
        "MALVIN_CURSOR_LIST_MODELS_TIMEOUT_MS",
        "Time limit for listing `cursor:` models, in ms (default 60000).",
    ),
    user(
        "MALVIN_CURSOR_SDK_BRIDGE",
        "Path to the Cursor SDK bridge script, instead of the embedded bridge.",
    ),
    user(
        "MALVIN_DISABLE_DYNAMIC_RPATH",
        "Build time: on/off; do not add a dynamic rpath when linking.",
    ),
    user(
        "MALVIN_DISABLE_LLD",
        "Build time: on/off; link with the default linker instead of `mold` or `lld`.",
    ),
    user(
        "MALVIN_FORCE_STDOUT_TEE",
        "On/off; tee agent output to stdout even when stdout is not a terminal.",
    ),
    user(
        "MALVIN_LOCAL_LLM_BASE_URL",
        "Base URL of the local LLM server, overriding the provider's default.",
    ),
    user(
        "MALVIN_LOCAL_LLM_MANAGER_LOCK",
        "Path of the local LLM manager's lock file (default `~/.malvinconf/local_llm_manager.lock`).",
    ),
    user(
        "MALVIN_LOCAL_LLM_MANAGER_SOCK",
        "Path of the local LLM manager's socket (default `~/.malvinconf/local_llm_manager.sock`).",
    ),
    user(
        "MALVIN_NODE",
        "Path to the `node` binary used for SDK bridges.",
    ),
    user(
        "MALVIN_NO_CGROUP",
        "On/off; do not contain agents in a systemd user scope (cgroup).",
    ),
    user(
        "MALVIN_NO_HERDR",
        "On/off; turn off Herdr pane status reports.",
    ),
    user(
        "MALVIN_NO_HERDR_LINGER",
        "On/off; do not leave the final Herdr status in the pane after exit.",
    ),
    user(
        "MALVIN_NPM",
        "Path to the `npm` binary used to install SDK bridges.",
    ),
    user(
        "MALVIN_OLLAMA",
        "Path to the `ollama` binary for local models.",
    ),
    user(
        "MALVIN_PI",
        "Path to the Pi package's `cli.js` or `rpc-entry.js`.",
    ),
    user(
        "MALVIN_PI_LIST_MODELS_TIMEOUT_MS",
        "Time limit for listing and updating `pi:` models, in ms (default 60000).",
    ),
    user(
        "MALVIN_SDK_DRAIN_IDLE_TIMEOUT_MS",
        "Longest silence from an agent before malvin stops waiting, in ms (default 600000).",
    ),
    user(
        "MALVIN_TIME_SINCE_LAST_CALL_SECONDS",
        "Idle seconds before the local LLM manager stops the model; overrides `time_since_last_call_seconds`.",
    ),
    provided(
        "MALVIN_DM_INDEX",
        "`[dm].on_emit` hook: 1-based index of the direct message within this malvin process.",
    ),
    provided(
        "MALVIN_RUN_DIR",
        "`[dm].on_emit` hook: the run directory, or empty.",
    ),
    provided(
        "MALVIN_WORKSPACE",
        "`[dm].on_emit` hook: the working directory of the malvin process.",
    ),
    internal(
        "MALVIN_BLACKLISTED_MODELS",
        "Models blacklisted by a parent malvin, inherited by child malvin processes.",
    ),
    internal(
        "MALVIN_CLAUDE_EFFORT",
        "Effort level passed from malvin to the Claude bridge.",
    ),
    internal(
        "MALVIN_CLAUDE_FAST",
        "Fast mode passed from malvin to the Claude bridge.",
    ),
    internal(
        "MALVIN_LIVE_HERDR",
        "Tests: allow live Herdr I/O when running under a test harness.",
    ),
    internal(
        "MALVIN_MODAL_LOGS",
        "Modal Sandbox scripts: the remote log directory.",
    ),
    internal(
        "MALVIN_MODAL_REMOTE",
        "Set inside a Modal Sandbox so the remote malvin relays DMs to the local one.",
    ),
    internal(
        "MALVIN_MODAL_WORK",
        "Modal Sandbox scripts: the remote working directory.",
    ),
    internal(
        "MALVIN_ACP_LOCK_DESCENDANT_PROBE",
        "Tests: ACP spawn lock child-process probe.",
    ),
    internal(
        "MALVIN_ACP_LOCK_PARENT_SLOT",
        "Tests: ACP spawn lock child-process probe.",
    ),
    internal(
        "MALVIN_ACP_LOCK_TOCTOU_PROBE",
        "Tests: ACP spawn lock child-process probe.",
    ),
    internal(
        "MALVIN_ACP_LOCK_TOCTOU_READY_DIR",
        "Tests: ACP spawn lock child-process probe.",
    ),
    internal(
        "MALVIN_ACP_LOCK_TOCTOU_SLOT",
        "Tests: ACP spawn lock child-process probe.",
    ),
    internal(
        "MALVIN_CODEX_FAIL_TURN",
        "Tests: make the mock Codex fail a turn.",
    ),
    internal("MALVIN_CODEX_HANG", "Tests: make the mock Codex hang."),
];

pub const TEST_ONLY_PREFIX: &str = "MALVIN_TEST_";

#[must_use]
pub fn env_setting(name: &str) -> Option<&'static EnvSetting> {
    ENV_SETTINGS.iter().find(|s| s.name == name)
}

#[must_use]
pub fn env_settings_doc() -> String {
    let mut out = String::from("| Variable | Meaning |\n|----------|---------|\n");
    for kind in [EnvKind::User, EnvKind::Provided] {
        for setting in ENV_SETTINGS.iter().filter(|s| s.kind == kind) {
            let _ = writeln!(out, "| `{}` | {} |", setting.name, setting.summary);
        }
    }
    out
}

#[cfg(test)]
#[path = "env_settings_tests.rs"]
mod tests;
