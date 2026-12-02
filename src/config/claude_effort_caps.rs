use std::path::PathBuf;

use serde_json::Value;

use super::thinking_level::{ThinkingLevel, joined_level_names};

const CACHE_FILE: &str = "claude_models.json";

#[must_use]
pub fn claude_models_cache_path() -> PathBuf {
    crate::workspace::workspace_paths::malvin_user_home_root().join(CACHE_FILE)
}

pub(crate) fn check_cached_claude_effort(slug: &str, level: ThinkingLevel) -> Result<(), String> {
    let Ok(body) = std::fs::read_to_string(claude_models_cache_path()) else {
        return Ok(());
    };
    check_effort_against_listing(&body, slug, level)
}

fn check_effort_against_listing(
    body: &str,
    slug: &str,
    level: ThinkingLevel,
) -> Result<(), String> {
    let Some(supported) = cached_effort_levels(body, slug) else {
        return Ok(());
    };
    if supported.contains(&level) {
        return Ok(());
    }
    let path = claude_models_cache_path();
    if supported.is_empty() {
        return Err(format!(
            "claude model `{slug}` does not support `effort` (per {})",
            path.display()
        ));
    }
    Err(format!(
        "effort for claude model `{slug}` must be one of {} (got `{}`, per {})",
        joined_level_names(&supported),
        level.name(),
        path.display()
    ))
}

fn cached_effort_levels(body: &str, slug: &str) -> Option<Vec<ThinkingLevel>> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(body) else {
        return None;
    };
    let item = items.iter().find(|item| names_model(item, slug))?;
    if item.get("supportsEffort").and_then(Value::as_bool) != Some(true) {
        return Some(Vec::new());
    }
    let levels = item
        .get("supportedEffortLevels")
        .and_then(Value::as_array)?;
    Some(
        levels
            .iter()
            .filter_map(Value::as_str)
            .filter_map(ThinkingLevel::parse)
            .collect(),
    )
}

fn names_model(item: &Value, slug: &str) -> bool {
    ["value", "resolvedModel"]
        .iter()
        .any(|key| item.get(*key).and_then(Value::as_str) == Some(slug))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = r#"[
        {"value":"opus","resolvedModel":"claude-opus-5-5","supportsEffort":true,
         "supportedEffortLevels":["low","medium","high","xhigh","max"]},
        {"value":"claude-opus-4-6","resolvedModel":"claude-opus-4-6","supportsEffort":true,
         "supportedEffortLevels":["low","medium","high","max"]},
        {"value":"claude-haiku-4-5-20251001","resolvedModel":"claude-haiku-4-5-20251001"}
    ]"#;

    #[test]
    fn listed_models_accept_only_their_levels() {
        let ok = check_effort_against_listing(LISTING, "claude-opus-4-6", ThinkingLevel::Max);
        assert!(ok.is_ok());
        let err = check_effort_against_listing(LISTING, "claude-opus-4-6", ThinkingLevel::Xhigh)
            .expect_err("opus 4.6 lacks xhigh");
        assert!(
            err.contains("low|medium|high|max") && err.contains("`xhigh`"),
            "{err}"
        );
        assert!(check_effort_against_listing(LISTING, "opus", ThinkingLevel::Xhigh).is_ok());
        assert!(
            check_effort_against_listing(LISTING, "claude-opus-5-5", ThinkingLevel::Xhigh).is_ok()
        );
    }

    #[test]
    fn a_listed_model_without_effort_support_rejects_any_effort() {
        let err =
            check_effort_against_listing(LISTING, "claude-haiku-4-5-20251001", ThinkingLevel::Low)
                .expect_err("haiku 4.5 has no effort");
        assert!(err.contains("does not support `effort`"), "{err}");
    }

    #[test]
    fn unlisted_models_and_unreadable_listings_fall_back_to_the_static_check() {
        assert!(check_effort_against_listing(LISTING, "sonnet", ThinkingLevel::Xhigh).is_ok());
        assert!(check_effort_against_listing("not json", "opus", ThinkingLevel::Low).is_ok());
    }
}
