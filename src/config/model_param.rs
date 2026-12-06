use crate::config::agy_model_caps::{
    agy_effort_suffix, cached_agy_model_caps, find_agy_model,
};
use crate::config::claude_model_caps::{cached_claude_model_caps, find_claude_model};
use crate::config::codex_model_caps::{cached_codex_model_caps, find_codex_model};
use crate::config::model_id_types::ModelParam;
use crate::config::thinking_level::{ThinkingLevel, level_names};

const THINKING: &str = "thinking";
const EFFORT: &str = "effort";
const FAST: &str = "fast";
const SERVICE: &str = "service";

impl ModelParam {
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Thinking(_) => THINKING,
            Self::Effort(_) => EFFORT,
            Self::Fast(_) => FAST,
            Self::Service(_) => SERVICE,
            Self::Passthrough { id, .. } => id,
        }
    }

    #[must_use]
    pub fn value_text(&self) -> String {
        match self {
            Self::Thinking(level) | Self::Effort(level) => level.name().to_owned(),
            Self::Fast(fast) => fast.to_string(),
            Self::Service(tier) => tier.clone(),
            Self::Passthrough { value, .. } => value.clone(),
        }
    }
}

pub(crate) fn cursor_params(raw: Vec<(String, String)>) -> Vec<ModelParam> {
    raw.into_iter()
        .map(|(id, value)| ModelParam::Passthrough { id, value })
        .collect()
}

pub(crate) fn pi_params(raw: &[(String, String)]) -> Result<Vec<ModelParam>, String> {
    raw.iter()
        .map(|(id, value)| match id.as_str() {
            THINKING => parse_level(THINKING, &ThinkingLevel::ALL, value).map(ModelParam::Thinking),
            other => Err(format!(
                "pi model bracket overrides only support `thinking` (got `{other}`)"
            )),
        })
        .collect()
}

pub(crate) fn codex_params(
    slug: &str,
    raw: &[(String, String)],
) -> Result<Vec<ModelParam>, String> {
    raw.iter()
        .map(|(id, value)| match id.as_str() {
            THINKING => codex_thinking(slug, value).map(ModelParam::Thinking),
            SERVICE if value.is_empty() => Err("codex service must be a non-empty catalog tier id".into()),
            SERVICE => Ok(ModelParam::Service(value.clone())),
            other => Err(format!(
                "codex model bracket overrides only support `thinking` and `service` (got `{other}`)",
            )),
        })
        .collect()
}

pub(crate) fn claude_params(
    slug: &str,
    raw: &[(String, String)],
) -> Result<Vec<ModelParam>, String> {
    raw.iter()
        .map(|(id, value)| match id.as_str() {
            EFFORT => claude_effort(slug, value).map(ModelParam::Effort),
            FAST => claude_fast(slug, value).map(ModelParam::Fast),
            other => Err(format!(
                "claude model bracket overrides only support `effort` and `fast` (got `{other}`)",
            )),
        })
        .collect()
}

pub(crate) fn agy_params(slug: &str, raw: &[(String, String)]) -> Result<Vec<ModelParam>, String> {
    if let Some((base, level)) = agy_effort_suffix(slug) {
        if raw.iter().any(|(id, _)| id == EFFORT) {
            return Err(format!(
                "agy model slug `{slug}` already names an effort level; omit `[effort=…]` or use base slug `{base}` with `[effort=…]`"
            ));
        }
        let caps = cached_agy_model_caps();
        if let Some(model) = find_agy_model(&caps, base) {
            model.check_effort(level)?;
        }
    }
    raw.iter()
        .map(|(id, value)| match id.as_str() {
            EFFORT => agy_effort(slug, value).map(ModelParam::Effort),
            other => Err(format!(
                "agy model bracket overrides only support `effort` (got `{other}`)"
            )),
        })
        .collect()
}

fn agy_effort(slug: &str, value: &str) -> Result<ThinkingLevel, String> {
    let level = parse_level(EFFORT, &ThinkingLevel::AGY_EFFORT, value)?;
    let caps = cached_agy_model_caps();
    find_agy_model(&caps, slug).map_or(Ok(level), |model| {
        model.check_effort(level).map(|()| level)
    })
}

fn codex_thinking(slug: &str, value: &str) -> Result<ThinkingLevel, String> {
    let level = parse_level(THINKING, &ThinkingLevel::ALL, value)?;
    let caps = cached_codex_model_caps();
    find_codex_model(&caps, slug).map_or(Ok(level), |model| {
        model.check_thinking(level).map(|()| level)
    })
}

fn claude_effort(slug: &str, value: &str) -> Result<ThinkingLevel, String> {
    let level = parse_level(EFFORT, &ThinkingLevel::CLAUDE_EFFORT, value)?;
    let caps = cached_claude_model_caps();
    find_claude_model(&caps, slug)
        .map_or(Ok(level), |model| model.check_effort(level).map(|()| level))
}

fn claude_fast(slug: &str, value: &str) -> Result<bool, String> {
    let fast = match value {
        "true" => true,
        "false" => false,
        other => return Err(format!("fast must be one of true|false (got `{other}`)")),
    };
    let caps = cached_claude_model_caps();
    find_claude_model(&caps, slug).map_or(Ok(fast), |model| model.check_fast(fast).map(|()| fast))
}

fn parse_level(
    label: &str,
    allowed: &[ThinkingLevel],
    value: &str,
) -> Result<ThinkingLevel, String> {
    ThinkingLevel::parse(value)
        .filter(|level| allowed.contains(level))
        .ok_or_else(|| {
            format!(
                "{label} must be one of {} (got `{value}`)",
                level_names(allowed).join("|")
            )
        })
}

#[cfg(test)]
#[path = "model_param_tests.rs"]
mod tests;
