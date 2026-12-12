use std::path::{Path, PathBuf};

use serde_json::Value;

use super::thinking_level::{ThinkingLevel, joined_level_names};

pub(crate) const ID_KEY: &str = "id";
pub(crate) const LEVELS_KEY: &str = "levels";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LevelSupport {
    Unknown,
    Unsupported,
    Levels(Vec<ThinkingLevel>),
}

impl LevelSupport {
    #[must_use]
    pub(crate) fn from_listed(listed: Option<Vec<ThinkingLevel>>) -> Self {
        match listed {
            None => Self::Unknown,
            Some(levels) if levels.is_empty() => Self::Unsupported,
            Some(levels) => Self::Levels(levels),
        }
    }

    #[must_use]
    pub(crate) fn levels(&self) -> &[ThinkingLevel] {
        match self {
            Self::Levels(levels) => levels,
            Self::Unknown | Self::Unsupported => &[],
        }
    }

    #[must_use]
    pub(crate) fn to_cache_value(&self) -> Value {
        match self {
            Self::Unknown => Value::Null,
            Self::Unsupported => Value::Array(Vec::new()),
            Self::Levels(levels) => levels.iter().map(|l| Value::from(l.name())).collect(),
        }
    }

    #[must_use]
    pub(crate) fn from_cache_row(row: &Value) -> Option<Self> {
        match row.get(LEVELS_KEY)? {
            Value::Null => Some(Self::Unknown),
            other => Some(Self::from_listed(Some(level_names(other)?))),
        }
    }
}

#[must_use]
pub(crate) fn level_names(value: &Value) -> Option<Vec<ThinkingLevel>> {
    Some(
        value
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter_map(ThinkingLevel::parse)
            .collect(),
    )
}

pub(crate) struct LevelCheck<'a> {
    pub(crate) backend: &'a str,
    pub(crate) param: &'a str,
    pub(crate) model: &'a str,
    pub(crate) cache: &'a Path,
}

impl LevelCheck<'_> {
    pub(crate) fn check(
        &self,
        support: &LevelSupport,
        requested: ThinkingLevel,
        sent: ThinkingLevel,
    ) -> Result<(), String> {
        let Self {
            backend,
            param,
            model,
            cache,
        } = self;
        match support {
            LevelSupport::Unknown => Ok(()),
            LevelSupport::Levels(levels) if levels.contains(&sent) => Ok(()),
            LevelSupport::Unsupported => Err(format!(
                "{backend} model `{model}` does not support `{param}` (per {})",
                cache.display()
            )),
            LevelSupport::Levels(levels) => Err(format!(
                "{param} for {backend} model `{model}` must be one of {} (got `{}`, per {})",
                joined_level_names(levels),
                requested.name(),
                cache.display()
            )),
        }
    }
}

#[must_use]
pub(crate) fn caps_cache_path(file: &str) -> PathBuf {
    crate::workspace::workspace_paths::malvin_user_home_root().join(file)
}

pub(crate) fn read_caps_cache<T>(file: &str, parse: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    crate::atomic_file::read_json_array(&caps_cache_path(file))
        .iter()
        .filter_map(parse)
        .collect()
}

pub(crate) fn write_caps_cache(file: &str, rows: &[Value]) -> Result<(), String> {
    crate::atomic_file::write_json_pretty(&caps_cache_path(file), &rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(support: &LevelSupport, level: ThinkingLevel) -> Result<(), String> {
        LevelCheck {
            backend: "test",
            param: "effort",
            model: "m",
            cache: Path::new("/c.json"),
        }
        .check(support, level, level)
    }

    #[test]
    fn unknown_passes_unsupported_rejects_levels_restrict() {
        assert!(check(&LevelSupport::Unknown, ThinkingLevel::Max).is_ok());
        let err = check(&LevelSupport::Unsupported, ThinkingLevel::Low).expect_err("none");
        assert!(err.contains("does not support `effort`"), "{err}");
        let levels = LevelSupport::Levels(vec![ThinkingLevel::Low, ThinkingLevel::High]);
        assert!(check(&levels, ThinkingLevel::High).is_ok());
        let err = check(&levels, ThinkingLevel::Max).expect_err("max");
        assert!(err.contains("low|high") && err.contains("`max`"), "{err}");
    }

    #[test]
    fn cache_value_round_trips_all_three_states() {
        for support in [
            LevelSupport::Unknown,
            LevelSupport::Unsupported,
            LevelSupport::Levels(vec![ThinkingLevel::Medium]),
        ] {
            let row = serde_json::json!({ "id": "m", "levels": support.to_cache_value() });
            assert_eq!(LevelSupport::from_cache_row(&row), Some(support));
        }
        assert_eq!(
            LevelSupport::from_cache_row(&serde_json::json!({ "id": "m" })),
            None
        );
        assert_eq!(LevelSupport::from_listed(None), LevelSupport::Unknown);
        assert_eq!(
            LevelSupport::from_listed(Some(vec![])),
            LevelSupport::Unsupported
        );
    }
}
