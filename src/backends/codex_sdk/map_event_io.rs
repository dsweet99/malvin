use serde_json::{Map, Value};

use crate::backends::cursor_sdk::protocol::ToolIo;
pub(super) fn tool_io(ty: &str, item: &Value) -> ToolIo {
    let (input_keys, output_keys): (&[&str], &[&str]) = match ty {
        "commandExecution" => (&["command", "cwd"], &["aggregatedOutput"]),
        "fileChange" => (&["changes"], &[]),
        "mcpToolCall" => (&["server", "tool", "arguments"], &["result", "error"]),
        "dynamicToolCall" => (&["namespace", "tool", "arguments"], &["contentItems"]),
        "webSearch" => (&["query", "action"], &["results"]),
        "imageView" => (&["path"], &[]),
        "sleep" => (&["durationMs"], &[]),
        "imageGeneration" => (&["revisedPrompt"], &["savedPath", "failure"]),
        "collabAgentToolCall" => (
            &["tool", "prompt", "model", "receiverThreadIds"],
            &["agentsStates"],
        ),
        _ => (&[], &[]),
    };
    let input: Map<String, Value> = input_keys
        .iter()
        .filter_map(|key| Some(((*key).to_string(), present(item, key)?.clone())))
        .collect();
    ToolIo {
        input: (!input.is_empty()).then_some(Value::Object(input)),
        output: output_keys
            .iter()
            .find_map(|key| present(item, key))
            .cloned(),
        exit_code: item.get("exitCode").and_then(Value::as_i64),
        backend_truncated: None,
    }
}

fn present<'a>(item: &'a Value, key: &str) -> Option<&'a Value> {
    item.get(key).filter(|value| !value.is_null())
}

#[cfg(test)]
mod tests {
    use super::{present, tool_io};
    use serde_json::json;

    #[test]
    fn command_has_input_output_and_exit_code() {
        let started =
            json!({"command": "ls", "cwd": "/w", "aggregatedOutput": null, "exitCode": null});
        let io = tool_io("commandExecution", &started);
        assert_eq!(io.input, Some(json!({"command": "ls", "cwd": "/w"})));
        assert_eq!((io.output, io.exit_code), (None, None));
        assert!(present(&started, "exitCode").is_none());
        let done = json!({"command": "ls", "cwd": "/w", "aggregatedOutput": "", "exitCode": 2});
        let io = tool_io("commandExecution", &done);
        assert_eq!((io.output, io.exit_code), (Some(json!("")), Some(2)));
    }

    #[test]
    fn mcp_call_reports_its_result_or_its_error() {
        let ok = json!({"server": "s", "tool": "t", "arguments": {"a": 1}, "result": {"content": []}, "error": null});
        let io = tool_io("mcpToolCall", &ok);
        assert_eq!(
            io.input,
            Some(json!({"server": "s", "tool": "t", "arguments": {"a": 1}}))
        );
        assert_eq!(io.output, Some(json!({"content": []})));
        let failed = json!({"tool": "t", "result": null, "error": {"message": "no"}});
        assert_eq!(
            tool_io("mcpToolCall", &failed).output,
            Some(json!({"message": "no"}))
        );
    }

    #[test]
    fn other_item_types_keep_their_own_fields() {
        for (ty, item, input, output) in [
            (
                "fileChange",
                json!({"changes": [{"path": "a"}]}),
                json!({"changes": [{"path": "a"}]}),
                None,
            ),
            (
                "dynamicToolCall",
                json!({"tool": "t", "contentItems": []}),
                json!({"tool": "t"}),
                Some(json!([])),
            ),
            (
                "webSearch",
                json!({"query": "q", "results": [1]}),
                json!({"query": "q"}),
                Some(json!([1])),
            ),
            (
                "imageView",
                json!({"path": "p"}),
                json!({"path": "p"}),
                None,
            ),
            (
                "sleep",
                json!({"durationMs": 5}),
                json!({"durationMs": 5}),
                None,
            ),
            (
                "imageGeneration",
                json!({"revisedPrompt": "r", "savedPath": "s"}),
                json!({"revisedPrompt": "r"}),
                Some(json!("s")),
            ),
            (
                "collabAgentToolCall",
                json!({"prompt": "p", "agentsStates": {}}),
                json!({"prompt": "p"}),
                Some(json!({})),
            ),
        ] {
            let io = tool_io(ty, &item);
            assert_eq!((io.input, io.output), (Some(input), output), "{ty}");
        }
        assert_eq!(
            tool_io("unknown", &json!({"x": 1})),
            super::ToolIo::default()
        );
    }
}
