use std::path::PathBuf;

use serde_json::Value;

use super::model_caps::{
    ID_KEY, LEVELS_KEY, LevelCheck, LevelSupport, caps_cache_path, level_names, read_caps_cache,
    write_caps_cache,
};
use super::thinking_level::{ThinkingLevel, joined_level_names};

const CACHE_FILE: &str = "agy_models.json";

#[must_use]
pub(crate) fn agy_models_cache_path() -> PathBuf {
    caps_cache_path(CACHE_FILE)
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
    pub(crate) effort: LevelSupport,
}

impl AgyModelCaps {
    fn from_cache_item(item: &Value) -> Option<Self> {
        let id = item.get(ID_KEY)?.as_str()?.to_owned();
        let effort = LevelSupport::from_cache_row(item).or_else(|| {
            Some(LevelSupport::from_listed(Some(level_names(
                item.get("effort")?,
            )?)))
        })?;
        Some(Self {
            display: item
                .get("display")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_owned(),
            id,
            effort,
        })
    }

    fn to_cache_item(&self) -> Value {
        serde_json::json!({
            ID_KEY: self.id,
            "display": self.display,
            LEVELS_KEY: self.effort.to_cache_value(),
        })
    }

    pub(crate) fn check_effort(&self, level: ThinkingLevel) -> Result<(), String> {
        LevelCheck {
            backend: "agy",
            param: "effort",
            model: &self.id,
            cache: &agy_models_cache_path(),
        }
        .check(&self.effort, level, level)
    }

    #[must_use]
    pub(crate) fn display_row(&self) -> (String, String) {
        let levels = self.effort.levels();
        if levels.is_empty() {
            return (self.id.clone(), self.display.clone());
        }
        (
            self.id.clone(),
            format!("{} effort={}", self.display, joined_level_names(levels)),
        )
    }
}

type AgyGroup = (String, String, Vec<ThinkingLevel>);

fn add_listing_row(rows: &mut Vec<AgyGroup>, slug: &str, display: &str) {
    let Some((base, level)) = agy_effort_suffix(slug) else {
        rows.push((slug.to_string(), display.to_string(), Vec::new()));
        return;
    };
    match rows.iter_mut().find(|(id, ..)| id == base) {
        Some((_, _, levels)) => levels.push(level),
        None => rows.push((base.to_string(), base_display(display), vec![level])),
    }
}

fn caps_from_group((id, display, mut levels): AgyGroup) -> AgyModelCaps {
    levels.sort_by_key(|level| ThinkingLevel::ALL.iter().position(|l| l == level));
    AgyModelCaps {
        id,
        display,
        effort: LevelSupport::from_listed(Some(levels)),
    }
}

#[must_use]
pub(crate) fn parse_agy_model_caps(body: &str) -> Vec<AgyModelCaps> {
    let mut rows: Vec<AgyGroup> = Vec::new();
    for (slug, display) in body.lines().filter_map(|line| line.split_once('\t')) {
        add_listing_row(&mut rows, slug.trim(), display.trim());
    }
    rows.into_iter().map(caps_from_group).collect()
}

fn base_display(display: &str) -> String {
    display
        .rsplit_once(" (")
        .map_or(display, |(base, _)| base)
        .to_string()
}

#[must_use]
pub(crate) fn find_agy_model<'a>(caps: &'a [AgyModelCaps], slug: &str) -> Option<&'a AgyModelCaps> {
    caps.iter().find(|model| model.id == slug)
}

pub(crate) fn write_agy_model_caps(caps: &[AgyModelCaps]) -> Result<(), String> {
    let rows: Vec<Value> = caps.iter().map(AgyModelCaps::to_cache_item).collect();
    write_caps_cache(CACHE_FILE, &rows)
}

#[must_use]
pub(crate) fn cached_agy_model_caps() -> Vec<AgyModelCaps> {
    read_caps_cache(CACHE_FILE, AgyModelCaps::from_cache_item)
}

#[cfg(test)]
#[path = "agy_model_caps_tests.rs"]
mod tests;
