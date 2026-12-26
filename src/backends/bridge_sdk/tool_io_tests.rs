use super::ToolIoLog;
use crate::backends::bridge_sdk::{StreamLog, handle_stream_event};
use crate::backends::cursor_sdk::protocol::{BridgeEvent, decode_event};
use crate::secret_mask::SecretMasker;
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;

const KEY: &str = "sk-test-0123456789abcdef";

struct Fixture {
    dir: tempfile::TempDir,
    log: StreamLog,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let trace = dir.path().join("trace.jsonl");
        let masker = SecretMasker::from_vars([("X_API_KEY".to_string(), KEY.to_string())]);
        let mut log = StreamLog::new(crate::agent_process::AgentIoOptions::Silent);
        log.tool_io = Some(ToolIoLog::beside_trace(&trace, masker));
        log.trace_path = Some(trace);
        Self { dir, log }
    }

    fn call(&self, phase: &str, id: &str, fields: Value) {
        let mut event =
            json!({"event": "tool_call", "phase": phase, "name": "Bash", "toolCallId": id});
        for (key, value) in fields.as_object().expect("object") {
            event[key] = value.clone();
        }
        self.event(&decode_event(&event.to_string()).expect("event"));
    }

    fn event(&self, event: &BridgeEvent) {
        handle_stream_event(&self.log, event);
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    fn records(&self) -> Vec<Value> {
        self.text("tool_io.jsonl")
            .lines()
            .map(|line| serde_json::from_str(line).expect("json line"))
            .collect()
    }
}

#[test]
fn a_call_is_recorded_once_with_full_input_output_and_exit_code() {
    let fx = Fixture::new();
    let input = json!({"command": "echo ".to_string() + &"long ".repeat(4000)});
    fx.call("start", "t1", json!({"input": input}));
    fx.call("update", "t1", json!({"input": input, "output": "partial"}));
    fx.call(
        "complete",
        "t1",
        json!({"input": input, "output": "hi\n", "exitCode": 0}),
    );
    let records = fx.records();
    assert_eq!(records.len(), 2, "{records:?}");
    assert_eq!(records[0]["phase"], "start");
    assert_eq!(records[0]["tool"], "shell");
    assert_eq!(records[0]["input"], input);
    assert!(records[0]["ts"].is_string());
    let mut end = records[1].clone();
    end.as_object_mut().expect("object").remove("ts");
    assert_eq!(
        end,
        json!({"toolCallId": "t1", "tool": "shell", "phase": "complete", "output": "hi\n",
               "outputBytes": 3, "outputShortened": false, "exitCode": 0})
    );
}

#[test]
fn the_trace_and_its_summary_do_not_gain_the_data() {
    let fx = Fixture::new();
    fx.call("start", "t1", json!({"input": {"command": "in-data"}}));
    fx.call(
        "complete",
        "t1",
        json!({"output": "out-data", "exitCode": 0}),
    );
    let trace = fx.text("trace.jsonl");
    assert_eq!(trace.lines().count(), 2);
    for absent in ["in-data", "out-data", "exitCode", "\"io\""] {
        assert!(!trace.contains(absent), "{absent}: {trace}");
    }
}

#[test]
fn secrets_are_masked_in_input_output_and_error() {
    let fx = Fixture::new();
    fx.call(
        "start",
        "t1",
        json!({"input": {"command": format!("curl -H {KEY}")}}),
    );
    fx.call(
        "error",
        "t1",
        json!({"output": [{"type": "text", "text": KEY}], "error": format!("bad {KEY}")}),
    );
    let text = fx.text("tool_io.jsonl");
    assert!(!text.contains(KEY), "{text}");
    assert_eq!(text.matches("[REDACTED:X_API_KEY]").count(), 3, "{text}");
}

#[test]
fn no_part_of_a_secret_survives_at_either_cut() {
    for offset in 0..KEY.len() {
        let fx = Fixture::new();
        let output =
            "x".repeat(4064 - offset) + KEY + &"y".repeat(9000) + KEY + &"z".repeat(4064 - offset);
        fx.call("complete", "t1", json!({"output": output, "error": output}));
        let text = fx.text("tool_io.jsonl");
        assert!(
            !text.contains("sk-") && !text.contains("cdef"),
            "offset {offset}"
        );
        assert_eq!(fx.records()[0]["outputShortened"], true);
    }
}

#[test]
fn parallel_calls_and_calls_without_a_start_keep_their_own_data() {
    let fx = Fixture::new();
    fx.call("start", "a", json!({"input": {"n": 1}}));
    fx.call("start", "b", json!({"input": {"n": 1}}));
    fx.call("complete", "b", json!({"output": "B"}));
    fx.call("complete", "a", json!({"output": "A"}));
    fx.call("complete", "c", json!({"input": {"n": 3}, "output": ""}));
    let records = fx.records();
    let seen: Vec<_> = records
        .iter()
        .map(|r| {
            (
                r["toolCallId"].as_str().expect("id"),
                &r["input"],
                &r["output"],
            )
        })
        .collect();
    let (one, three, null) = (json!({"n": 1}), json!({"n": 3}), Value::Null);
    let (a, b, empty) = (json!("A"), json!("B"), json!(""));
    assert_eq!(
        seen,
        [
            ("a", &one, &null),
            ("b", &one, &null),
            ("b", &null, &b),
            ("a", &null, &a),
            ("c", &three, &empty)
        ]
    );
}

#[test]
fn input_that_changes_before_the_end_is_recorded_again() {
    let fx = Fixture::new();
    fx.call("start", "t", json!({"input": {}}));
    fx.call("start", "t", json!({"input": {}}));
    fx.call(
        "complete",
        "t",
        json!({"input": {"q": 1}, "backendTruncated": {"args": true}}),
    );
    let records = fx.records();
    assert_eq!(records.len(), 2);
    assert_eq!(records[1]["input"], json!({"q": 1}));
    assert_eq!(records[1]["backendTruncated"], json!({"args": true}));
    assert!(
        records[1].get("output").is_none(),
        "absent output is not invented"
    );
}

#[test]
fn an_unfinished_call_keeps_its_input_and_its_id_can_be_reused_next_turn() {
    let fx = Fixture::new();
    let done = decode_event(r#"{"event":"run_done","status":"cancelled"}"#).expect("done");
    for _ in 0..2 {
        fx.call("start", "agy-step-2", json!({"input": {"n": 1}}));
        fx.event(&done);
    }
    assert_eq!(fx.records().len(), 2);
}

#[test]
fn the_file_is_private_and_a_failed_write_does_not_stop_the_run() {
    let fx = Fixture::new();
    fx.call("complete", "t", json!({}));
    let path = fx.dir.path().join("tool_io.jsonl");
    let mode = std::fs::metadata(&path).expect("file").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    std::fs::remove_file(&path).expect("remove");
    std::fs::create_dir(&path).expect("block the path");
    fx.call("complete", "t", json!({"output": "x"}));
    assert_eq!(fx.text("trace.jsonl").lines().count(), 2);
}

#[test]
fn nothing_is_written_when_recording_is_off() {
    let mut fx = Fixture::new();
    fx.log.tool_io = None;
    fx.call("complete", "t", json!({"output": "x"}));
    assert!(!fx.dir.path().join("tool_io.jsonl").exists());
}

#[test]
fn an_id_reused_after_its_call_finished_records_the_same_input_again() {
    let fx = Fixture::new();
    for _ in 0..2 {
        fx.call("start", "agy-step-2", json!({"input": {"n": 1}}));
        fx.call("complete", "agy-step-2", json!({"output": "x"}));
    }
    let with_input = fx.records().iter().filter(|r| r["input"]["n"] == 1).count();
    assert_eq!(with_input, 2);
}

#[test]
fn a_new_session_records_beside_its_trace_unless_the_setting_is_off() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        let config = crate::workspace::workspace_paths::malvin_home_config_path();
        std::fs::create_dir_all(config.parent().expect("parent")).expect("mkdir");
        for (setting, on) in [("true", true), ("false", false)] {
            std::fs::write(&config, format!("[logs]\ntool_io = {setting}\n")).expect("config");
            let run = tempfile::tempdir().expect("tempdir");
            let log = StreamLog::from_spawn(&spawn_args(run.path()));
            let end = r#"{"event":"tool_call","phase":"complete","toolCallId":"t","output":"x"}"#;
            handle_stream_event(&log, &decode_event(end).expect("event"));
            assert!(run.path().join("trace.jsonl").is_file());
            assert_eq!(run.path().join("tool_io.jsonl").is_file(), on, "{setting}");
        }
    });
}

fn spawn_args(run: &std::path::Path) -> crate::backends::bridge_sdk::BridgeSpawnArgs<'_> {
    static MODEL: std::sync::LazyLock<crate::config::model_id::ParsedModel> =
        std::sync::LazyLock::new(|| {
            crate::config::model_id::parse_model_id("claude:haiku").expect("model")
        });
    crate::backends::bridge_sdk::BridgeSpawnArgs {
        cwd: run,
        model: &MODEL,
        thinking: None,
        io: crate::agent_process::AgentIoOptions::Silent,
        run_dir: Some(run.to_path_buf()),
        gate_iteration: crate::gate_loop_session::GateIterationCell::default(),
        trace_path: None,
        timing: None,
    }
}
