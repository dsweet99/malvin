use serde_json::Value;

use crate::tool_summary::{TOOL_DISPLAY_MAX_WIDTH, shorten_middle};

const SUMMARY_ARG_KEYS: [&str; 10] = [
    "CommandLine",
    "Action",
    "Path",
    "AbsolutePath",
    "TargetFile",
    "SearchPath",
    "DirectoryPath",
    "Query",
    "Url",
    "Prompt",
];

pub(crate) fn tool_summary(name: Option<&str>, params: Option<&Value>) -> String {
    let label = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("tool");
    let params = params.and_then(Value::as_object);
    let arg = SUMMARY_ARG_KEYS
        .iter()
        .find_map(|key| {
            let value = params?
                .iter()
                .find_map(|(wire, value)| wire.eq_ignore_ascii_case(key).then_some(value))?;
            summary_arg_text(value)
        })
        .or_else(|| params.and_then(fallback_summary_arg));
    arg.map_or_else(
        || label.to_string(),
        |arg| format!("{label} {}", shorten_middle(&arg, TOOL_DISPLAY_MAX_WIDTH)),
    )
}

fn summary_arg_text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty())
}

fn fallback_summary_arg(params: &serde_json::Map<String, Value>) -> Option<String> {
    (!params.is_empty())
        .then(|| serde_json::to_string(&Value::Object(params.clone())).ok())
        .flatten()
        .filter(|text| !text.is_empty())
}
