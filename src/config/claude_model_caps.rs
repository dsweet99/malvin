use std::path::PathBuf;

use serde_json::Value;

use super::model_caps::{
    ID_KEY, LEVELS_KEY, LevelCheck, LevelSupport, caps_cache_path, level_names, read_caps_cache,
    write_caps_cache,
};
use super::thinking_level::ThinkingLevel;

const CACHE_FILE: &str = "claude_models.json";
const SDK_DEFAULT_ALIAS: &str = "default";

#[must_use]
pub fn claude_models_cache_path() -> PathBuf {
    caps_cache_path(CACHE_FILE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClaudeModelCaps {
    pub(crate) id: String,
    pub(crate) resolved: Option<String>,
    pub(crate) display: Option<String>,
    pub(crate) effort: LevelSupport,
    pub(crate) fast: bool,
}

impl ClaudeModelCaps {
    fn from_sdk_item(item: &Value) -> Option<Self> {
        let id = item.get("value")?.as_str().filter(|id| !id.is_empty())?;
        let text = |key: &str| item.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Self {
            id: id.to_owned(),
            resolved: text("resolvedModel"),
            display: text("displayName"),
            effort: sdk_effort(item),
            fast: item.get("supportsFastMode").and_then(Value::as_bool) == Some(true),
        })
    }

    fn from_cache_item(item: &Value) -> Option<Self> {
        let Some(effort) = LevelSupport::from_cache_row(item) else {
            return Self::from_sdk_item(item);
        };
        let text = |key: &str| item.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Self {
            id: text(ID_KEY)?,
            resolved: text("resolved"),
            display: text("display"),
            effort,
            fast: item.get("fast").and_then(Value::as_bool) == Some(true),
        })
    }

    fn to_cache_item(&self) -> Value {
        serde_json::json!({
            ID_KEY: self.id,
            "resolved": self.resolved,
            "display": self.display,
            LEVELS_KEY: self.effort.to_cache_value(),
            "fast": self.fast,
        })
    }

    #[must_use]
    pub(crate) fn is_sdk_default_alias(&self) -> bool {
        self.id == SDK_DEFAULT_ALIAS
    }

    pub(crate) fn check_effort(&self, level: ThinkingLevel) -> Result<(), String> {
        LevelCheck {
            backend: "claude",
            param: "effort",
            model: &self.id,
            cache: &claude_models_cache_path(),
        }
        .check(&self.effort, level, level)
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

fn sdk_effort(item: &Value) -> LevelSupport {
    let declared = item.get("supportsEffort").and_then(Value::as_bool);
    let listed = item.get("supportedEffortLevels").and_then(level_names);
    match (declared, listed) {
        (Some(false), _) => LevelSupport::Unsupported,
        (_, Some(levels)) if !levels.is_empty() => LevelSupport::Levels(levels),
        (Some(true), _) => LevelSupport::Levels(ThinkingLevel::CLAUDE_EFFORT.to_vec()),
        (None, listed) => LevelSupport::from_listed(listed),
    }
}

#[must_use]
pub(crate) fn parse_claude_model_caps(body: &str) -> Vec<ClaudeModelCaps> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(ClaudeModelCaps::from_sdk_item)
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

pub(crate) fn write_claude_model_caps(caps: &[ClaudeModelCaps]) -> Result<(), String> {
    let rows: Vec<Value> = caps.iter().map(ClaudeModelCaps::to_cache_item).collect();
    write_caps_cache(CACHE_FILE, &rows)
}

#[must_use]
pub(crate) fn cached_claude_model_caps() -> Vec<ClaudeModelCaps> {
    read_caps_cache(CACHE_FILE, ClaudeModelCaps::from_cache_item)
}

#[cfg(test)]
#[path = "claude_model_caps_tests.rs"]
mod tests;
