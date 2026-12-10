use std::process::Command;

use crate::config::claude_model_caps::{
    ClaudeModelCaps, cached_claude_model_caps, parse_claude_model_caps, write_claude_model_caps,
};
use crate::config::thinking_level::{ThinkingLevel, joined_level_names};

const LIST_SCRIPT: &str = "list_models.js";

fn default_effort() -> String {
    joined_level_names(&ThinkingLevel::CLAUDE_EFFORT)
}

pub use crate::config::claude_model_caps::claude_models_cache_path;

pub fn refresh_claude_models() -> Result<(), String> {
    let bridge = super::claude_sdk::bridge_path::resolve_bridge_js()?;
    let script = bridge.with_file_name(LIST_SCRIPT);
    if !script.is_file() {
        return Err(format!(
            "Claude model-list script missing: {}",
            script.display()
        ));
    }
    let node = crate::backends::cursor_sdk::node_resolve::resolve_node_bin()?;
    let mut cmd = Command::new(node);
    cmd.arg(script);
    let output = crate::command_output_timeout::command_output_with_timeout(
        cmd,
        crate::backends::model_list_timeout::model_list_timeout(
            crate::config::model_id::ModelBackend::Claude,
        ),
        "claude model list",
    )?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "claude model list failed: {}",
            err.trim().chars().take(240).collect::<String>()
        ));
    }
    let caps = parse_claude_model_caps(&String::from_utf8_lossy(&output.stdout));
    if display_rows(&caps).is_empty() {
        return Err("claude model list returned no models".into());
    }
    write_claude_model_caps(&caps)
}

#[must_use]
pub fn list_claude_display_models() -> Vec<(String, String)> {
    let cached = display_rows(&cached_claude_model_caps());
    if cached.is_empty() {
        builtin_models()
    } else {
        cached
    }
}

#[must_use]
pub fn builtin_models() -> Vec<(String, String)> {
    vec![
        (
            "sonnet".into(),
            format!("Claude Sonnet effort={}", default_effort()),
        ),
        (
            "opus".into(),
            format!("Claude Opus effort={} fast=true|false", default_effort()),
        ),
        (
            "haiku".into(),
            format!("Claude Haiku effort={}", default_effort()),
        ),
    ]
}

fn display_rows(caps: &[ClaudeModelCaps]) -> Vec<(String, String)> {
    caps.iter()
        .filter(|model| !model.is_sdk_default_alias())
        .map(model_row)
        .collect()
}

fn model_row(model: &ClaudeModelCaps) -> (String, String) {
    let name = model.display.as_deref().unwrap_or(&model.id);
    let mut detail = format!("Claude {name}");
    let levels = model.effort.levels();
    if !levels.is_empty() {
        detail = format!("{detail} effort={}", joined_level_names(levels));
    }
    if model.fast {
        detail.push_str(" fast=true|false");
    }
    (model.id.clone(), detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::config::model_caps::LevelSupport;

    fn parse_models(body: &str) -> Vec<(String, String)> {
        display_rows(&parse_claude_model_caps(body))
    }

    #[test]
    fn parses_sdk_models_and_skips_default() {
        let body = r#"[{"value":"default","displayName":"Default"},
            {"value":"opus","displayName":"Opus 5.5","supportedEffortLevels":["low","max"],"supportsFastMode":true},
            {"value":"haiku","displayName":"Haiku"}]"#;
        let rows = parse_models(body);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            (
                "opus".into(),
                "Claude Opus 5.5 effort=low|max fast=true|false".into()
            )
        );
        assert_eq!(rows[1], ("haiku".into(), "Claude Haiku".into()));
        assert!(parse_models("not json").is_empty());
    }

    #[test]
    fn cache_round_trip_and_fallback() {
        crate::test_support::test_utils::with_isolated_home(|_| {
            assert_eq!(list_claude_display_models(), builtin_models());
            let caps = parse_claude_model_caps(r#"[{"value":"fable","displayName":"Fable"}]"#);
            write_claude_model_caps(&caps).expect("write");
            assert_eq!(cached_claude_model_caps(), caps);
            assert_eq!(
                list_claude_display_models(),
                vec![("fable".to_string(), "Claude Fable".to_string())]
            );
            write_claude_model_caps(&[]).expect("write");
            assert_eq!(list_claude_display_models(), builtin_models());
        });
    }

    #[test]
    fn a_cache_of_raw_sdk_rows_from_older_malvin_still_reads() {
        crate::test_support::test_utils::with_isolated_home(|_| {
            crate::atomic_file::replace_atomically(
                &claude_models_cache_path(),
                r#"[{"value":"fable","displayName":"Fable","supportsEffort":false}]"#,
            )
            .expect("write");
            let caps = cached_claude_model_caps();
            assert_eq!(caps.len(), 1);
            assert_eq!(caps[0].effort, LevelSupport::Unsupported);
        });
    }
}
