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
    let path = codex_models_cache_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let items: Vec<Value> = caps.iter().map(CodexModelCaps::to_cache_item).collect();
    let body = serde_json::to_string_pretty(&items).map_err(|e| e.to_string())?;
    std::fs::write(&path, body).map_err(|e| format!("write {}: {e}", path.display()))
}

#[must_use]
pub(crate) fn cached_codex_model_caps() -> Vec<CodexModelCaps> {
    let Ok(body) = std::fs::read_to_string(codex_models_cache_path()) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&body) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(CodexModelCaps::from_cache_item)
        .collect()
}

#[cfg(test)]
#[path = "codex_model_caps_tests.rs"]
mod tests;
