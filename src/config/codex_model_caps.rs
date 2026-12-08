use std::path::PathBuf;

use serde_json::Value;

use super::thinking_level::{ThinkingLevel, joined_level_names};

const CACHE_FILE: &str = "codex_models.json";

#[must_use]
pub(crate) fn codex_models_cache_path() -> PathBuf {
    crate::workspace::workspace_paths::malvin_user_home_root().join(CACHE_FILE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodexModelCaps {
    pub(crate) id: String,
    pub(crate) thinking: Vec<ThinkingLevel>,
}

impl CodexModelCaps {
    #[must_use]
    pub(crate) fn from_catalog_row(row: &Value) -> Option<Self> {
        let id = row.get("id")?.as_str()?.to_owned();
        let thinking = row
            .get("supportedReasoningEfforts")
            .and_then(Value::as_array)
            .map(|efforts| {
                efforts
                    .iter()
                    .filter_map(|e| e.get("reasoningEffort").and_then(Value::as_str))
                    .filter_map(ThinkingLevel::parse)
                    .collect()
            })
            .unwrap_or_default();
        Some(Self { id, thinking })
    }

    fn from_cache_item(item: &Value) -> Option<Self> {
        let id = item.get("id")?.as_str()?.to_owned();
        let thinking = item
            .get("thinking")?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter_map(ThinkingLevel::parse)
            .collect();
        Some(Self { id, thinking })
    }

    fn to_cache_item(&self) -> Value {
        let names: Vec<&str> = self.thinking.iter().map(|level| level.name()).collect();
        serde_json::json!({ "id": self.id, "thinking": names })
    }

    pub(crate) fn check_thinking(&self, level: ThinkingLevel) -> Result<(), String> {
        let wire = level.codex_wire();
        if self.thinking.is_empty() || self.thinking.contains(&wire) {
            return Ok(());
        }
        Err(format!(
            "thinking for codex model `{}` must be one of {} (got `{}`, per {})",
            self.id,
            joined_level_names(&self.thinking),
            level.name(),
            codex_models_cache_path().display()
        ))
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
    let items: Vec<Value> = caps.iter().map(CodexModelCaps::to_cache_item).collect();
    crate::atomic_file::write_json_pretty(&codex_models_cache_path(), &items)
}

#[must_use]
pub(crate) fn cached_codex_model_caps() -> Vec<CodexModelCaps> {
    crate::atomic_file::read_json_array(&codex_models_cache_path())
        .iter()
        .filter_map(CodexModelCaps::from_cache_item)
        .collect()
}

#[cfg(test)]
#[path = "codex_model_caps_tests.rs"]
mod tests;
