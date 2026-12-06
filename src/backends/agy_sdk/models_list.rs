use std::process::Command;
use std::time::Duration;

use crate::config::thinking_level::{ThinkingLevel, joined_level_names};

use super::agy_sdk::bridge_install::{LIST_MODELS_SCRIPT, ensure_installed};

const LIST_TIMEOUT: Duration = Duration::from_mins(1);
const ERROR_CHARS: usize = 240;

pub fn list_agy_display_models() -> Result<Vec<(String, String)>, String> {
    super::agy_sdk::auth::ensure_agy_authenticated().map_err(|error| error.0)?;
    let bridge = ensure_installed()?;
    let mut cmd = Command::new(&bridge.python);
    cmd.arg(bridge.script(LIST_MODELS_SCRIPT));
    let output = crate::command_output_timeout::command_output_with_timeout(
        cmd,
        LIST_TIMEOUT,
        "agy model list",
    )?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "agy model list failed: {}",
            err.trim().chars().take(ERROR_CHARS).collect::<String>()
        ));
    }
    let rows = parse_models(&String::from_utf8_lossy(&output.stdout));
    if rows.is_empty() {
        return Err("agy model list returned no Gemini models".into());
    }
    Ok(rows)
}

pub(crate) fn parse_models(body: &str) -> Vec<(String, String)> {
    let thinking = joined_level_names(&ThinkingLevel::AGY);
    serde_json::from_str::<Vec<(String, String)>>(body.trim())
        .unwrap_or_default()
        .into_iter()
        .map(|(id, display)| (id, format!("{display} thinking={thinking}")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_models;

    #[test]
    fn parses_rows_and_appends_thinking_levels() {
        let rows = parse_models(r#"[["gemini-4-hydrogen","Gemini 4 Hydrogen"]]"#);
        assert_eq!(
            rows,
            vec![(
                "gemini-4-hydrogen".to_string(),
                "Gemini 4 Hydrogen thinking=minimal|low|medium|high|xhigh".to_string()
            )]
        );
        assert!(parse_models("not json").is_empty());
    }
}
