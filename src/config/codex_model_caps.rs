use std::path::PathBuf;

use serde_json::Value;

use super::model_caps::{
    ID_KEY, LEVELS_KEY, LevelCheck, LevelSupport, caps_cache_path, level_names, read_caps_cache,
    write_caps_cache,
};
use super::thinking_level::ThinkingLevel;

const CACHE_FILE: &str = "codex_models.json";

#[must_use]
pub(crate) fn codex_models_cache_path() -> PathBuf {
    caps_cache_path(CACHE_FILE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodexModelCaps {
    pub(crate) id: String,
    pub(crate) thinking: LevelSupport,
}

impl CodexModelCaps {
    #[must_use]
    pub(crate) fn from_catalog_row(row: &Value) -> Option<Self> {
        let id = row.get("id")?.as_str()?.to_owned();
        let listed = row
            .get("supportedReasoningEfforts")
            .and_then(Value::as_array)
            .map(|efforts| {
                efforts
                    .iter()
                    .filter_map(|e| e.get("reasoningEffort").and_then(Value::as_str))
                    .filter_map(ThinkingLevel::parse)
                    .collect()
            });
        Some(Self {
            id,
            thinking: LevelSupport::from_listed(listed),
        })
    }

    fn from_cache_item(item: &Value) -> Option<Self> {
        let id = item.get(ID_KEY)?.as_str()?.to_owned();
        let thinking = LevelSupport::from_cache_row(item).or_else(|| {
            let legacy = level_names(item.get("thinking")?)?;
            Some(LevelSupport::from_listed(
                Some(legacy).filter(|l| !l.is_empty()),
            ))
        })?;
        Some(Self { id, thinking })
    }

    fn to_cache_item(&self) -> Value {
        serde_json::json!({ ID_KEY: self.id, LEVELS_KEY: self.thinking.to_cache_value() })
    }

    pub(crate) fn check_thinking(&self, level: ThinkingLevel) -> Result<(), String> {
        LevelCheck {
            backend: "codex",
            param: "thinking",
            model: &self.id,
            cache: &codex_models_cache_path(),
        }
        .check(&self.thinking, level, level.codex_wire())
    }
}

#[must_use]
pub(crate) fn resolve_codex_family<'a>(slug: &str, ids: &[&'a str]) -> Option<&'a str> {
    if let Some(exact) = ids.iter().find(|id| **id == slug) {
        return Some(exact);
    }
    let prefix = format!("{slug}-");
    ids.iter().find(|id| id.starts_with(&prefix)).copied()
}

#[must_use]
pub(crate) fn find_codex_model<'a>(
    caps: &'a [CodexModelCaps],
    slug: &str,
) -> Option<&'a CodexModelCaps> {
    let ids: Vec<&str> = caps.iter().map(|model| model.id.as_str()).collect();
    let id = resolve_codex_family(slug, &ids)?;
    caps.iter().find(|model| model.id == id)
}

pub(crate) fn write_codex_model_caps(caps: &[CodexModelCaps]) -> Result<(), String> {
    let rows: Vec<Value> = caps.iter().map(CodexModelCaps::to_cache_item).collect();
    write_caps_cache(CACHE_FILE, &rows)
}

#[must_use]
pub(crate) fn cached_codex_model_caps() -> Vec<CodexModelCaps> {
    read_caps_cache(CACHE_FILE, CodexModelCaps::from_cache_item)
}

#[cfg(test)]
#[path = "codex_model_caps_tests.rs"]
mod tests;
