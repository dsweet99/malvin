use crate::sync_recover::MutexExt;
use std::time::{Duration, Instant};

use crate::agent_process::AgentJsonlTrace;
use crate::output::{AgentTeeDirection, AgentTeeStdoutEvent, WHO_T};
use crate::tool_summary::{humanize_duration, tool_summary_stdout_display};

use super::bridge_sdk::spawn_args::ToolCallStart;
use super::bridge_sdk::stream_log::StreamLog;

pub(crate) fn append_trace_line(session: &StreamLog, line: &str) {
    let Some(path) = session.trace_path.as_ref() else {
        return;
    };
    let trace = AgentJsonlTrace::new(path.clone(), "sdk".into());
    trace.append_line("in", line);
}

pub(crate) struct ToolCallFields<'a> {
    pub phase: &'a str,
    pub name: Option<&'a str>,
    pub summary: Option<&'a str>,
    pub tool_call_id: Option<&'a str>,
    pub error: Option<&'a str>,
}

pub(crate) fn emit_tool(session: &StreamLog, fields: ToolCallFields<'_>) {
    let ToolCallFields {
        phase,
        name,
        summary,
        tool_call_id,
        error,
    } = fields;
    let mut payload = serde_json::json!({
        "event": "tool_call",
        "phase": phase,
        "name": name,
        "tool": crate::tool_summary::std_tool_name(name),
        "summary": summary,
        "toolCallId": tool_call_id,
    });
    if let Some(error) = error {
        payload["error"] = serde_json::Value::from(error);
    }
    append_trace_line(session, &payload.to_string());
    let subject = summary.or(name).unwrap_or("tool");
    let phase = match phase {
        "end" | "done" => "complete",
        other => other,
    };
    match phase {
        "start" => note_tool_start(session, tool_call_id, subject),
        "complete" | "error" => finish_tool_call(
            session,
            &DoneLineInput {
                tool_call_id,
                subject,
                name,
                phase,
            },
            error,
        ),
        _ => {}
    }
}

fn finish_tool_call(session: &StreamLog, input: &DoneLineInput<'_>, error: Option<&str>) {
    let plain = format_tool_done_line(session, input);
    if !session.io.tees() {
        return;
    }
    let plain = append_tool_error(plain, input.phase, error);
    tee_tool_line(session, &plain);
}

pub(crate) fn clear_tool_starts(session: &StreamLog) {
    session.tool_starts.lock_recover().clear();
}

const ANON_TOOL_ID: &str = "__malvin_anon_tool__";

fn note_tool_start(session: &StreamLog, tool_call_id: Option<&str>, summary: &str) {
    let id = tool_call_id
        .filter(|s| !s.is_empty())
        .unwrap_or(ANON_TOOL_ID);
    let mut starts = session.tool_starts.lock_recover();
    starts.insert(
        id.to_string(),
        ToolCallStart {
            started: Instant::now(),
            summary: summary.to_string(),
        },
    );
}

fn take_tool_start(session: &StreamLog, tool_call_id: Option<&str>) -> Option<ToolCallStart> {
    let mut starts = session.tool_starts.lock_recover();
    if let Some(id) = tool_call_id.filter(|s| !s.is_empty()) {
        return starts.remove(id);
    }
    starts.remove(ANON_TOOL_ID)
}

struct DoneLineInput<'a> {
    tool_call_id: Option<&'a str>,
    subject: &'a str,
    name: Option<&'a str>,
    phase: &'a str,
}

fn format_tool_done_line(session: &StreamLog, input: &DoneLineInput<'_>) -> String {
    let start = take_tool_start(session, input.tool_call_id);
    let from_start = start.as_ref().map_or("", |s| s.summary.as_str());
    let base = if input.subject.len() >= from_start.len() {
        input.subject
    } else if !from_start.is_empty() {
        from_start
    } else {
        input.subject
    };
    let elapsed = start
        .as_ref()
        .map_or(Duration::ZERO, |s| s.started.elapsed());
    record_completed_tool_wall(session, input.name, elapsed);
    compose_tool_done_line(base, input.name, input.phase, elapsed)
}

fn record_completed_tool_wall(session: &StreamLog, name: Option<&str>, elapsed: Duration) {
    let Some(timing) = session.timing.as_ref() else {
        return;
    };
    let mut guard = timing.lock_recover();
    guard.add_tool_call_wall(crate::tool_summary::sdk_tool_kind(name), elapsed);
}

pub(super) fn compose_tool_done_line(
    base: &str,
    name: Option<&str>,
    phase: &str,
    elapsed: Duration,
) -> String {
    let dur = humanize_duration(elapsed);
    let is_run = base.starts_with("Run ")
        || name.is_some_and(|n| n.eq_ignore_ascii_case("shell") || n.eq_ignore_ascii_case("bash"));
    if phase == "error" {
        return format!("{base} · {dur} · ✗");
    }
    if is_run {
        format!("{base} · {dur} · ✓")
    } else {
        format!("{base} · {dur}")
    }
}

pub(super) fn append_tool_error(line: String, phase: &str, error: Option<&str>) -> String {
    let Some(error) = error.filter(|_| phase == "error") else {
        return line;
    };
    let one_line = error.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.is_empty() {
        return line;
    }
    format!("{line} {one_line}")
}

fn tee_tool_line(session: &StreamLog, plain: &str) {
    let display = tool_summary_stdout_display(plain);
    let ts = crate::output::timestamp_now_string();
    crate::output::print_stdout_agent_tool_summary_tee(
        &AgentTeeStdoutEvent {
            direction: AgentTeeDirection::FromAgent,
            who: WHO_T,
            line: plain,
            ts: &ts,
            emit_stdout_markdown: session.io.emit_stdout_markdown(),
            dim_payload: false,
        },
        &display,
    );
}

#[cfg(test)]
mod tests {
    use super::{append_tool_error, compose_tool_done_line};
    use std::time::Duration;
    #[test]
    fn append_tool_error_follows_cross_mark_on_one_line_and_append_tool_error_ignores_success_and_empty()
     {
        {
            let line = append_tool_error(
                "Read plan.md · 3ms · ✗".into(),
                "error",
                Some("missing field `path`\n  at line 1"),
            );
            assert_eq!(
                line,
                "Read plan.md · 3ms · ✗ missing field `path` at line 1"
            );
        }
        {
            let base = "Read a · 1ms".to_string();
            assert_eq!(append_tool_error(base.clone(), "complete", Some("x")), base);
            assert_eq!(append_tool_error(base.clone(), "error", Some("  ")), base);
            assert_eq!(append_tool_error(base.clone(), "error", None), base);
        }
    }

    #[test]
    fn compose_tool_done_line_run_success() {
        let line = compose_tool_done_line(
            "Run ls -ltr",
            Some("shell"),
            "complete",
            Duration::from_millis(12),
        );
        assert_eq!(line, "Run ls -ltr · 12ms · ✓");
    }

    #[test]
    fn compose_tool_done_line_run_error() {
        let line = compose_tool_done_line(
            "Run false · exit 1",
            Some("shell"),
            "error",
            Duration::from_millis(5),
        );
        assert_eq!(line, "Run false · exit 1 · 5ms · ✗");
    }

    #[test]
    fn completed_shell_records_execute_wall_time() {
        use super::super::bridge_sdk::stream_log::StreamLog;
        use std::sync::{Arc, Mutex};
        let timing = Arc::new(Mutex::new(crate::run_timing::RunTiming::default()));
        let mut session = StreamLog::new(crate::agent_process::AgentIoOptions::Silent);
        session.timing = Some(Arc::clone(&timing));
        super::emit_tool(
            &session,
            super::ToolCallFields {
                phase: "start",
                name: Some("shell"),
                summary: Some("Run true"),
                tool_call_id: Some("t-wall"),
                error: None,
            },
        );
        std::thread::sleep(Duration::from_millis(15));
        super::emit_tool(
            &session,
            super::ToolCallFields {
                phase: "complete",
                name: Some("shell"),
                summary: Some("Run true"),
                tool_call_id: Some("t-wall"),
                error: None,
            },
        );
        let ms = timing
            .lock()
            .unwrap()
            .counters
            .tool_walls
            .total()
            .as_millis();
        assert!(ms >= 10, "tool wall ms={ms}");
    }

    #[test]
    fn trace_record_carries_real_and_standard_tool_names() {
        use super::super::bridge_sdk::stream_log::StreamLog;
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("trace.jsonl");
        let mut session = StreamLog::new(crate::agent_process::AgentIoOptions::Silent);
        session.trace_path = Some(path.clone());
        super::emit_tool(
            &session,
            super::ToolCallFields {
                phase: "start",
                name: Some("run_command"),
                summary: Some("Run ls"),
                tool_call_id: Some("t-std"),
                error: None,
            },
        );
        let trace = std::fs::read_to_string(path).unwrap();
        assert!(trace.contains("\"name\":\"run_command\""), "{trace}");
        assert!(trace.contains("\"tool\":\"shell\""), "{trace}");
    }

    #[test]
    fn compose_tool_done_line_read_with_size() {
        let line = compose_tool_done_line(
            "Read README.md · 183 B",
            Some("read"),
            "complete",
            Duration::from_millis(200),
        );
        assert_eq!(line, "Read README.md · 183 B · 200ms");
    }
}
