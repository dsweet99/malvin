use super::agent_tee::{
    AgentTeeDirection, AgentTeeLineFmt, AgentTeeStdoutEvent, agent_tee_display_line,
    agent_tee_log_line, format_line_agent_ansi_payload, print_stdout_agent_tee_line,
    print_stdout_agent_tee_line_with_timestamp, print_stdout_agent_tool_summary_tee,
};
use crate::ansi_strip::strip_ansi_escapes;
use crate::output::stdout_log_pair::agent_tee_log_prefix;
use crate::terminal_palette::ansi_body;

fn timestamp_present_on_agent_tee_helpers() {
    let ts = "20260413.121314.015";
    let ctx = AgentTeeLineFmt {
        ts,
        direction: AgentTeeDirection::FromAgent,
        who: "<check_plan",
        line: "[thinking]",
        dim_payload: true,
    };
    let tool_log = super::format_line_with_timestamp(ts, "<check_plan", "Run echo hi · 1ms · ✓");
    let tee_log = agent_tee_log_line(&ctx);
    assert!(
        super::is_log_timestamp_token(tool_log.split_whitespace().next().unwrap_or("")),
        "tool summary log should start with timestamp token; got {tool_log:?}"
    );
    assert!(
        super::is_log_timestamp_token(tee_log.split_whitespace().next().unwrap_or("")),
        "agent_tee_log_line should include timestamp; got {tee_log:?}"
    );
    let prefix = agent_tee_log_prefix(&AgentTeeLineFmt {
        ts,
        direction: AgentTeeDirection::FromAgent,
        who: "<router",
        line: "",
        dim_payload: false,
    });
    assert!(
        prefix.starts_with("20260413"),
        "markdown/log prefix should include timestamp; got {prefix:?}"
    );
}

fn agent_display_and_log_helpers_include_timestamp_on_stdout_formatted_lines() {
    let ctx = AgentTeeLineFmt {
        ts: "20260413.121314.015",
        direction: AgentTeeDirection::ToAgent,
        who: "malvin",
        line: "hello",
        dim_payload: false,
    };
    let plain_agent = format_line_agent_ansi_payload(&ctx);
    assert!(
        !plain_agent.contains("20260413"),
        "raw non-timestamp helper remains non-ts"
    );
    assert!(agent_tee_display_line(&ctx).contains("hello"));
    assert!(
        !agent_tee_display_line(&ctx).starts_with("20260413"),
        "live stdout display must omit wall-clock prefix"
    );
    assert!(agent_tee_log_line(&ctx).starts_with("20260413"));
    assert!(agent_tee_log_prefix(&ctx).starts_with("20260413"));
    print_stdout_agent_tee_line(AgentTeeDirection::FromAgent, "<w", "probe");
    print_stdout_agent_tee_line_with_timestamp(&AgentTeeStdoutEvent {
        direction: AgentTeeDirection::ToAgent,
        who: "w",
        line: "plain",
        ts: "t",
        emit_stdout_markdown: false,
        dim_payload: false,
    });
    print_stdout_agent_tool_summary_tee(
        &AgentTeeStdoutEvent {
            direction: AgentTeeDirection::FromAgent,
            who: "k",
            line: "Run cargo test · 1.0s · ✓",
            ts: "ts",
            emit_stdout_markdown: false,
            dim_payload: false,
        },
        "Run cargo test · 1.0s · ✓",
    );
}

fn tool_line_display_has_no_space_after_pipe_while_thought_keeps_it() {
    let tee_line = |who, line| AgentTeeLineFmt {
        ts: "20260413.121314.015",
        direction: AgentTeeDirection::FromAgent,
        who,
        line,
        dim_payload: false,
    };
    let tool = tee_line(crate::output::WHO_T, "Read a.rs · 22ms");
    let thought = tee_line(crate::output::WHO_B, "thinking");

    assert_eq!(
        strip_ansi_escapes(&format_line_agent_ansi_payload(&tool)),
        "t|Read a.rs · 22ms"
    );
    assert_eq!(
        crate::output::format_line_stdout(tool.who, tool.line),
        "t|Read a.rs · 22ms"
    );
    assert_eq!(
        strip_ansi_escapes(&format_line_agent_ansi_payload(&thought)),
        "b| thinking"
    );
}

fn ansi_agent_tee_directions_use_distinct_bracket_colors() {
    let _: Option<super::agent_tee::AgentTeeStdoutEvent> = None;
    let _: Option<super::agent_tee_markdown::TermimadStdoutGate> = None;
    let to_line = format_line_agent_ansi_payload(&AgentTeeLineFmt {
        ts: "20260413.121314.015",
        direction: AgentTeeDirection::ToAgent,
        who: ">stem",
        line: "out",
        dim_payload: false,
    });
    let from_line = format_line_agent_ansi_payload(&AgentTeeLineFmt {
        ts: "20260413.121314.015",
        direction: AgentTeeDirection::FromAgent,
        who: "<stem",
        line: "in",
        dim_payload: false,
    });
    assert!(to_line.contains('\x1b'));
    assert!(from_line.contains('\x1b'));
    assert_ne!(to_line, from_line);
    assert!(to_line.ends_with("out"));
    assert!(
        from_line.contains(&format!("{}in", ansi_body())),
        "FromAgent payload should be white; got {from_line:?}"
    );
    assert!(!to_line.starts_with("20260413"));
    assert!(!from_line.starts_with("20260413"));
}

fn agent_message_prefix_rendered_payload_uses_white() {
    use super::agent_tee_markdown::agent_rendered_markup_payload;
    use crate::output::stdout_log_pair::{AgentTeeLineFmt, format_line_agent_ansi_payload};

    let ctx = AgentTeeLineFmt {
        ts: "20260413.121314.015",
        direction: AgentTeeDirection::FromAgent,
        who: "<stem",
        line: "hello agent",
        dim_payload: false,
    };
    let white = agent_rendered_markup_payload("hello agent");
    assert!(
        white.contains(&format!("{}hello agent", ansi_body())),
        "white wrapper should color agent payload; got {white:?}"
    );
    let prefix = format_line_agent_ansi_payload(&AgentTeeLineFmt { line: "", ..ctx });
    let full = format!("{prefix}{white}");
    assert!(
        full.contains(&white),
        "prefix-rendered tee line should carry white payload; got {full:?}"
    );
}

fn ansi_agent_tee_agent_message_payload_uses_white() {
    let line = format_line_agent_ansi_payload(&AgentTeeLineFmt {
        ts: "20260413.121314.015",
        direction: AgentTeeDirection::FromAgent,
        who: "<stem",
        line: "hello agent",
        dim_payload: false,
    });
    let white = format!(
        "{}hello agent{}",
        ansi_body(),
        crate::terminal_palette::ANSI_RESET
    );
    assert!(
        line.contains(&white),
        "regular agent payload should be white; got {line:?}"
    );
}

fn ansi_agent_tee_can_dim_payload_text() {
    let line = format_line_agent_ansi_payload(&AgentTeeLineFmt {
        ts: "20260413.121314.015",
        direction: AgentTeeDirection::FromAgent,
        who: "<stem",
        line: "[thinking]",
        dim_payload: true,
    });
    assert!(line.contains("\x1b[38;2;128;132;148m[thinking]\x1b[0m"));
    assert!(!line.starts_with("20260413"));
}

#[test]
fn merged_timestamp_present_on_agent_tee_helpers() {
    timestamp_present_on_agent_tee_helpers();
    agent_display_and_log_helpers_include_timestamp_on_stdout_formatted_lines();
    tool_line_display_has_no_space_after_pipe_while_thought_keeps_it();
    ansi_agent_tee_directions_use_distinct_bracket_colors();
    agent_message_prefix_rendered_payload_uses_white();
    ansi_agent_tee_agent_message_payload_uses_white();
    ansi_agent_tee_can_dim_payload_text();
}
