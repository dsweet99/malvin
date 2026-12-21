#[path = "model_id_params.rs"]
mod model_id_params;
pub use model_id_params::{RawParam, format_bracket_params, split_bracket_params};
#[path = "model_id_bridge_specs.rs"]
mod model_id_bridge_specs;
#[path = "model_id_legacy.rs"]
mod model_id_legacy;
#[path = "model_id_spec.rs"]
mod model_id_spec;
pub use model_id_spec::BackendSpec;

pub use super::model_id_types::{
    AGY_PREFIX, CLAUDE_PREFIX, CODEX_PREFIX, CURSOR_ALIAS_PREFIX, GROK_PREFIX, LOCAL_PREFIX,
    MINI_PREFIX, ModelBackend, ModelParam, OPENROUTER_PREFIX, PI_PREFIX, PRIME_PREFIX, ParsedModel,
    RPI_PREFIX, UNPREFIXED_MODEL_MESSAGE,
};

impl ModelBackend {
    pub const ALL: [Self; 5] = [Self::Cursor, Self::Pi, Self::Codex, Self::Claude, Self::Agy];

    #[must_use]
    pub const fn spec(self) -> &'static dyn BackendSpec {
        match self {
            Self::Cursor => &model_id_spec::CursorSpec,
            Self::Pi => &model_id_spec::PiSpec,
            Self::Codex => &model_id_spec::CodexSpec,
            Self::Claude => &model_id_bridge_specs::ClaudeSpec,
            Self::Agy => &model_id_bridge_specs::AgySpec,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        self.spec().label()
    }

    #[must_use]
    pub fn drain_idle_prefix(self) -> &'static str {
        self.spec().drain_idle_prefix()
    }

    #[must_use]
    pub fn wire_label(self) -> &'static str {
        self.spec().wire_label()
    }

    #[must_use]
    pub fn bridge_wire_model(self, model: &ParsedModel) -> String {
        debug_assert_eq!(self, model.backend);
        self.spec().wire_model(model)
    }
}

impl std::fmt::Display for ParsedModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.canonical())
    }
}

impl ParsedModel {
    #[must_use]
    pub fn canonical(&self) -> String {
        let base = format!("{}{}", self.backend.spec().prefix(), self.slug);
        if self.params.is_empty() {
            base
        } else {
            format!("{base}{}", format_bracket_params(&self.params))
        }
    }

    #[must_use]
    pub fn identity_key(&self) -> String {
        let mut params = self.params.clone();
        params.sort_by(|a, b| a.id().cmp(b.id()));
        Self {
            params,
            ..self.clone()
        }
        .canonical()
    }

    #[must_use]
    pub const fn is_pi(&self) -> bool {
        matches!(self.backend, ModelBackend::Pi)
    }

    #[must_use]
    pub const fn is_codex(&self) -> bool {
        matches!(self.backend, ModelBackend::Codex)
    }

    #[must_use]
    pub const fn is_claude(&self) -> bool {
        matches!(self.backend, ModelBackend::Claude)
    }

    #[must_use]
    pub fn pi_provider_and_model(&self) -> Option<(&str, &str)> {
        if !matches!(self.backend, ModelBackend::Pi) {
            return None;
        }
        let (provider, model) =
            split_first_slash(&self.slug).filter(|(p, m)| !p.is_empty() && !m.is_empty())?;
        if provider.eq_ignore_ascii_case("local") {
            return split_first_slash(model)
                .filter(|(p, m)| !p.is_empty() && !m.is_empty())
                .or(Some(("ollama", model)));
        }
        Some((provider, model))
    }

    #[must_use]
    pub fn cursor_bridge_model(&self) -> String {
        if self.params.is_empty() {
            self.slug.clone()
        } else {
            format!("{}{}", self.slug, format_bracket_params(&self.params))
        }
    }

    #[must_use]
    pub fn thinking_level(&self) -> Option<crate::config::thinking_level::ThinkingLevel> {
        self.params.iter().find_map(|p| match p {
            ModelParam::Thinking(level) => Some(*level),
            _ => None,
        })
    }

    #[must_use]
    pub fn service_param(&self) -> Option<&str> {
        self.params.iter().find_map(|p| match p {
            ModelParam::Service(tier) => Some(tier.as_str()),
            _ => None,
        })
    }
}

pub fn parse_model_id(raw: &str) -> Result<ParsedModel, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(UNPREFIXED_MODEL_MESSAGE.to_string());
    }
    model_id_params::reject_model_list_in_id(raw)?;
    if let Some(rest) = raw.strip_prefix(CURSOR_ALIAS_PREFIX) {
        return ModelBackend::Cursor.spec().parse_slug(rest);
    }
    for backend in ModelBackend::ALL {
        let spec = backend.spec();
        if let Some(rest) = raw.strip_prefix(spec.prefix()) {
            return spec.parse_slug(rest);
        }
    }
    Err(model_id_legacy::legacy_or_unprefixed_error(raw))
}

fn split_first_slash(s: &str) -> Option<(&str, &str)> {
    s.split_once('/')
}

pub fn require_config_model(raw: &str) -> Result<ParsedModel, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return parse_model_id(crate::workspace::support_paths::DEFAULT_CLI_MODEL);
    }
    parse_model_id(raw)
}

#[must_use]
pub fn model_identity_key(raw: &str) -> String {
    parse_model_id(raw).map_or_else(|_| raw.trim().to_string(), |model| model.identity_key())
}

pub fn require_prefixed_model(raw: &str) -> Result<String, String> {
    Ok(parse_model_id(raw)?.canonical())
}

#[cfg(test)]
#[path = "model_id_tests.rs"]
mod model_id_tests;
