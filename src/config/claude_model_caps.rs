use std::path::PathBuf;

use serde_json::Value;

use super::thinking_level::{ThinkingLevel, joined_level_names};

const CACHE_FILE: &str = "claude_models.json";
const SDK_DEFAULT_ALIAS: &str = "default";

#[must_use]
pub fn claude_models_cache_path() -> PathBuf {
    crate::workspace::workspace_paths::malvin_user_home_root().join(CACHE_FILE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClaudeModelCaps {
    pub(crate) id: String,
    pub(crate) resolved: Option<String>,
    pub(crate) display: Option<String>,
    pub(crate) effort: Vec<ThinkingLevel>,
    pub(crate) fast: bool,
}

impl ClaudeModelCaps {
    fn from_item(item: &Value) -> Option<Self> {
        let id = item.get("value")?.as_str().filter(|id| !id.is_empty())?;
        let text = |key: &str| item.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Self {
            id: id.to_owned(),
            resolved: text("resolvedModel"),
            display: text("displayName"),
            effort: effort_levels(item),
            fast: item.get("supportsFastMode").and_then(Value::as_bool) == Some(true),
        })
    }

    #[must_use]
    pub(crate) fn is_sdk_default_alias(&self) -> bool {
        self.id == SDK_DEFAULT_ALIAS
    }

    pub(crate) fn check_effort(&self, level: ThinkingLevel) -> Result<(), String> {
        if self.effort.contains(&level) {
            return Ok(());
        }
        let path = claude_models_cache_path();
        if self.effort.is_empty() {
            return Err(format!(
                "claude model `{}` does not support `effort` (per {})",
                self.id,
                path.display()
            ));
        }
        Err(format!(
            "effort for claude model `{}` must be one of {} (got `{}`, per {})",
            self.id,
            joined_level_names(&self.effort),
            level.name(),
            path.display()
        ))
    }

    pub(crate) fn check_fast(&self, fast: bool) -> Result<(), String> {
        if !fast || self.fast {
            return Ok(());
        }
        Err(format!(
            "claude model `{}` does not support `fast=true` (per {})",
            self.id,
            claude_models_cache_path().display()
        ))
    }
}

fn effort_levels(item: &Value) -> Vec<ThinkingLevel> {
    let declared = item.get("supportsEffort").and_then(Value::as_bool);
    if declared == Some(false) {
        return Vec::new();
    }
    let listed: Vec<ThinkingLevel> = item
        .get("supportedEffortLevels")
        .and_then(Value::as_array)
        .map(|levels| {
            levels
                .iter()
                .filter_map(Value::as_str)
                .filter_map(ThinkingLevel::parse)
                .collect()
        })
        .unwrap_or_default();
    if listed.is_empty() && declared == Some(true) {
        return ThinkingLevel::CLAUDE_EFFORT.to_vec();
    }
    listed
}

#[must_use]
pub(crate) fn parse_claude_model_caps(body: &str) -> Vec<ClaudeModelCaps> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(ClaudeModelCaps::from_item)
        .collect()
}

#[must_use]
pub(crate) fn find_claude_model<'a>(
    caps: &'a [ClaudeModelCaps],
    slug: &str,
) -> Option<&'a ClaudeModelCaps> {
    caps.iter().find(|model| model.id == slug).or_else(|| {
        caps.iter()
            .find(|model| model.resolved.as_deref() == Some(slug))
    })
}

#[must_use]
pub(crate) fn cached_claude_model_caps() -> Vec<ClaudeModelCaps> {
    std::fs::read_to_string(claude_models_cache_path())
        .map(|body| parse_claude_model_caps(&body))
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "claude_model_caps_tests.rs"]
mod tests;
