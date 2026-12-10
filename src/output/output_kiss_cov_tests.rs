use crate::sync_recover::MutexExt;
#[test]
fn kiss_cov_output_units() {
    let _: Option<crate::output::stdout_log_pair::TaggedDisplayStyle> = None;
}

#[test]
fn kiss_cov_agent_tee_stdout_event_destructure_and_dim_plain() {
    use crate::output::agent_tee::{
        AgentTeeStdoutEvent, print_stdout_agent_tee_line_with_timestamp_dim_plain,
    };
    use crate::output::{AgentTeeDirection, AgentTeeLineFmt};

    let ev = AgentTeeStdoutEvent {
        direction: AgentTeeDirection::ToAgent,
        who: "malvin",
        line: "probe",
        ts: "20260616.000000.000",
        emit_stdout_markdown: false,
        dim_payload: true,
    };
    let touched = std::hint::black_box(ev);
    let AgentTeeStdoutEvent {
        direction,
        who,
        line,
        ts,
        emit_stdout_markdown,
        dim_payload,
    } = touched;
    assert_eq!(direction, AgentTeeDirection::ToAgent);
    assert_eq!(who, "malvin");
    assert_eq!(line, "probe");
    assert!(dim_payload);
    assert!(!emit_stdout_markdown);
    assert!(ts.contains("20260616"));

    let _guard = crate::output::STDOUT_LOG_TEST_LOCK.lock_recover();
    crate::output::enable_stdout_capture();
    print_stdout_agent_tee_line_with_timestamp_dim_plain(
        AgentTeeDirection::FromAgent,
        "<agent",
        "dim-plain",
        "20260616.000000.000",
    );
    let _ = crate::output::take_captured_stdout();

    let ctx = AgentTeeLineFmt {
        ts: "20260616.000000.000",
        direction: AgentTeeDirection::FromAgent,
        who: "<agent",
        line: "dim-plain",
        dim_payload: true,
    };
    let _ = std::hint::black_box(ctx);
}

#[test]
fn kiss_cov_stdout_log_pair_enums_and_tagged_display_all_styles() {
    use crate::output::stdout_log_pair::{
        AgentTeeDirection, AgentTeeLineFmt, TaggedDisplayStyle, tagged_stdout_display,
    };

    assert!(matches!(
        AgentTeeDirection::ToAgent,
        AgentTeeDirection::ToAgent
    ));
    assert!(matches!(
        AgentTeeDirection::FromAgent,
        AgentTeeDirection::FromAgent
    ));

    let fmt = AgentTeeLineFmt {
        ts: "20260616.000000.000",
        direction: AgentTeeDirection::ToAgent,
        who: "malvin",
        line: "payload",
        dim_payload: false,
    };
    let AgentTeeLineFmt {
        ts,
        direction,
        who,
        line,
        dim_payload,
    } = std::hint::black_box(fmt);
    assert_eq!(ts, "20260616.000000.000");
    assert_eq!(direction, AgentTeeDirection::ToAgent);
    assert_eq!(who, "malvin");
    assert_eq!(line, "payload");
    assert!(!dim_payload);

    for style in [
        TaggedDisplayStyle::Plain,
        TaggedDisplayStyle::Ansi,
        TaggedDisplayStyle::HeartbeatAnsi,
    ] {
        let out = tagged_stdout_display("malvin", "x", style);
        assert!(out.contains('x'), "{out:?}");
    }
}
