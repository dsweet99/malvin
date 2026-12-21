pub const GROK_PREFIX: &str = "grok:";
pub const PI_PREFIX: &str = "pi:";
pub const CODEX_PREFIX: &str = "codex:";
pub const CLAUDE_PREFIX: &str = "claude:";
pub const AGY_PREFIX: &str = "agy:";

pub const MINI_PREFIX: &str = "mini:";
pub const RPI_PREFIX: &str = "rpi:";
pub const OPENROUTER_PREFIX: &str = "openrouter:";
pub const LOCAL_PREFIX: &str = "local:";
pub const PRIME_PREFIX: &str = "prime:";
pub const CURSOR_ALIAS_PREFIX: &str = "cursor:";

pub const UNPREFIXED_MODEL_MESSAGE: &str = "model id must use a `grok:`, `pi:`, `codex:`, `claude:`, or `agy:` prefix (for example `grok:auto`, `pi:openai/gpt-4o`, `codex:gpt-5.6`, `claude:sonnet`, or `agy:gemini-4-hydrogen`)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelParam {
    Thinking(crate::config::thinking_level::ThinkingLevel),
    Effort(crate::config::thinking_level::ThinkingLevel),
    Fast(bool),
    Service(String),
    Passthrough { id: String, value: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelBackend {
    Cursor,
    Pi,
    Codex,
    Claude,
    Agy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedModel {
    pub backend: ModelBackend,
    pub slug: String,
    pub params: Vec<ModelParam>,
}
