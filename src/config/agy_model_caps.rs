use std::path::PathBuf;

use serde_json::Value;

use super::thinking_level::{ThinkingLevel, joined_level_names};

const CACHE_FILE: &str = "agy_models.json";

#[must_use]
pub(crate) fn agy_models_cache_path() -> PathBuf {
    crate::workspace::workspace_paths::malvin_user_home_root().join(CACHE_FILE)
}

#[must_use]
pub(crate) fn agy_effort_suffix(slug: &str) -> Option<(&str, ThinkingLevel)> {
    let (base, suffix) = slug.rsplit_once('-')?;
    ThinkingLevel::parse(suffix)
        .filter(|level| ThinkingLevel::AGY_EFFORT.contains(level))
        .map(|level| (base, level))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgyModelCaps {
    pub(crate) id: String,
    pub(crate) display: String,
    pub(crate) effort: Vec<ThinkingLevel>,
}

impl AgyModelCaps {
    fn from_cache_item(item: &Value) -> Option<Self> {
        let id = item.get("id")?.as_str()?.to_owned();
        let effort = item
            .get("effort")?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter_map(ThinkingLevel::parse)
            .collect();
        Some(Self {
            id: id.clone(),
            display: item
                .get("display")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_owned(),
            effort,
        })
    }

    fn to_cache_item(&self) -> Value {
        let names: Vec<&str> = self.effort.iter().map(|level| level.name()).collect();
        serde_json::json!({ "id": self.id, "display": self.display, "effort": names })
    }

    pub(crate) fn check_effort(&self, level: ThinkingLevel) -> Result<(), String> {
        if self.effort.contains(&level) {
            return Ok(());
        }
        let path = agy_models_cache_path();
        if self.effort.is_empty() {
            return Err(format!(
                "agy model `{}` does not support `effort` (per {})",
                self.id,
                path.display()
            ));
        }
        Err(format!(
            "effort for agy model `{}` must be one of {} (got `{}`, per {})",
            self.id,
            joined_level_names(&self.effort),
            level.name(),
            path.display()
        ))
    }

    #[must_use]
    pub(crate) fn display_row(&self) -> (String, String) {
        if self.effort.is_empty() {
            return (self.id.clone(), self.display.clone());
        }
        let efforts = joined_level_names(&self.effort);
        (
            self.id.clone(),
            format!("{} effort={efforts}", self.display),
        )
    }
}

#[must_use]
pub(crate) fn parse_agy_model_caps(body: &str) -> Vec<AgyModelCaps> {
    let mut rows: Vec<AgyModelCaps> = Vec::new();
    for (slug, display) in body.lines().filter_map(|line| line.split_once('\t')) {
        let (slug, display) = (slug.trim(), display.trim());
        let Some((base, level)) = agy_effort_suffix(slug) else {
            rows.push(AgyModelCaps {
                id: slug.to_string(),
                display: display.to_string(),
                effort: Vec::new(),
            });
            continue;
        };
        if let Some(row) = rows.iter_mut().find(|row| row.id == base) {
            row.effort.push(level);
            continue;
        }
        rows.push(AgyModelCaps {
            id: base.to_string(),
            display: base_display(display),
            effort: vec![level],
        });
    }
    for row in &mut rows {
        row.effort
            .sort_by_key(|level| ThinkingLevel::ALL.iter().position(|l| l == level));
    }
    rows
}

fn base_display(display: &str) -> String {
    display
        .rsplit_once(" (")
        .map_or(display, |(base, _)| base)
        .to_string()
}

#[must_use]
pub(crate) fn find_agy_model<'a>(
    caps: &'a [AgyModelCaps],
    slug: &str,
) -> Option<&'a AgyModelCaps> {
    caps.iter().find(|model| model.id == slug)
}

pub(crate) fn write_agy_model_caps(caps: &[AgyModelCaps]) -> Result<(), String> {
    let path = agy_models_cache_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let items: Vec<Value> = caps.iter().map(AgyModelCaps::to_cache_item).collect();
    let body = serde_json::to_string_pretty(&items).map_err(|e| e.to_string())?;
    std::fs::write(&path, body).map_err(|e| format!("write {}: {e}", path.display()))
}

#[must_use]
pub(crate) fn cached_agy_model_caps() -> Vec<AgyModelCaps> {
    let Ok(body) = std::fs::read_to_string(agy_models_cache_path()) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&body) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(AgyModelCaps::from_cache_item)
        .collect()
}

#[cfg(test)]
#[path = "agy_model_caps_tests.rs"]
mod tests;
