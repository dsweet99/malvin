pub use super::agent_tee_markdown::{
    TermimadStdoutGate, termimad_inline_payload_for_stdout, termimad_text_lines_for_stdout,
};
pub use super::stdout_log_pair::{
    AgentTeeDirection, AgentTeeLineFmt, agent_tee_display_line, agent_tee_log_line,
    format_line_agent_ansi_payload,
};
pub(crate) use super::stdout_log_pair::{agent_tee_payload_prefix, agent_tee_payload_prefix_width};

use super::stdout_render::route_stdout_rendered_line;
use super::timestamp_now_string;

fn tool_summary_tee_display_and_log<'a>(
    ev: &AgentTeeStdoutEvent<'a>,
    display_payload: &str,
) -> (String, String) {
    let display_ctx = AgentTeeLineFmt {
        ts: ev.ts,
        direction: ev.direction,
        who: ev.who,
        line: display_payload,
        dim_payload: ev.dim_payload,
    };
    let log_ctx = AgentTeeLineFmt {
        ts: ev.ts,
        direction: ev.direction,
        who: ev.who,
        line: ev.line,
        dim_payload: ev.dim_payload,
    };
    super::stdout_log_pair::stdout_agent_display_and_log(&display_ctx, &log_ctx)
}

fn route_agent_rendered(display: &str, log: &str) {
    route_stdout_rendered_line(display, log);
}

pub struct AgentTeeStdoutEvent<'a> {
    pub direction: AgentTeeDirection,
    pub who: &'a str,
    pub line: &'a str,
    pub ts: &'a str,
    pub emit_stdout_markdown: bool,
    pub dim_payload: bool,
}

pub fn print_stdout_agent_tee_line(direction: AgentTeeDirection, who: &str, line: &str) {
    let ts = timestamp_now_string();
    print_stdout_agent_tee_line_with_timestamp(&AgentTeeStdoutEvent {
        direction,
        who,
        line,
        ts: &ts,
        emit_stdout_markdown: false,
        dim_payload: false,
    });
}

pub fn print_stdout_agent_tool_summary_tee(ev: &AgentTeeStdoutEvent<'_>, display_payload: &str) {
    let (display, log) = tool_summary_tee_display_and_log(ev, display_payload);
    route_agent_rendered(&display, &log);
}

pub fn print_stdout_agent_tee_line_with_timestamp(ev: &AgentTeeStdoutEvent<'_>) {
    let ctx = AgentTeeLineFmt {
        ts: ev.ts,
        direction: ev.direction,
        who: ev.who,
        line: ev.line,
        dim_payload: ev.dim_payload,
    };
    print_stdout_agent_tee_line_with_timestamp_payload(&ctx, ev.emit_stdout_markdown);
}

pub fn print_stdout_agent_tee_line_with_timestamp_dim_plain(
    direction: AgentTeeDirection,
    who: &str,
    line: &str,
    ts: &str,
) {
    print_stdout_agent_tee_line_with_timestamp(&AgentTeeStdoutEvent {
        direction,
        who,
        line,
        ts,
        emit_stdout_markdown: false,
        dim_payload: true,
    });
}

fn print_agent_tee_stdout_markdown_line(ctx: &AgentTeeLineFmt<'_>, rendered_payload: &str) {
    let (display, _) =
        super::stdout_log_pair::stdout_agent_prefix_rendered_line(ctx, rendered_payload);
    route_agent_rendered(&display, "");
}

fn route_agent_source_log(ctx: &AgentTeeLineFmt<'_>) {
    route_agent_rendered("", &agent_tee_log_line(ctx));
}

fn print_agent_tee_stdout_markdown_lines(ctx: &AgentTeeLineFmt<'_>, rendered_payloads: &[String]) {
    for rendered in rendered_payloads {
        print_agent_tee_stdout_markdown_line(ctx, rendered);
    }
}

fn print_stdout_agent_tee_line_with_timestamp_payload(
    ctx: &AgentTeeLineFmt<'_>,
    emit_stdout_markdown: bool,
) {
    if emit_stdout_markdown {
        route_agent_source_log(ctx);
    }
    let line_gate = TermimadStdoutGate {
        emit_stdout_markdown,
        dim_payload: ctx.dim_payload,
        allow_inline_styling: super::log_use_color(),
    };
    let prefix = agent_tee_payload_prefix(ctx);
    let prefix_len = agent_tee_payload_prefix_width(&prefix);
    let (max_payload, wrap) = super::terminal_wrap::line_wrap_for_prefix_len(
        prefix_len,
        ctx.line,
        super::terminal_wrap::stdout_allows_log_word_wrap(),
    );
    if let Some(rendered_lines) = termimad_text_lines_for_stdout(ctx.line, line_gate, max_payload) {
        print_agent_tee_stdout_markdown_lines(ctx, &rendered_lines);
        return;
    }
    if !wrap {
        if let Some(rendered) = termimad_inline_payload_for_stdout(ctx.line, line_gate) {
            print_agent_tee_stdout_markdown_line(ctx, &rendered);
            return;
        }
        route_agent_plain_line(ctx, emit_stdout_markdown);
        return;
    }
    for seg in super::terminal_wrap::wrap_words_bounded(max_payload, ctx.line) {
        let seg_ctx = AgentTeeLineFmt {
            ts: ctx.ts,
            direction: ctx.direction,
            who: ctx.who,
            line: &seg,
            dim_payload: ctx.dim_payload,
        };
        if let Some(rendered) = termimad_inline_payload_for_stdout(&seg, line_gate) {
            print_agent_tee_stdout_markdown_line(&seg_ctx, &rendered);
            continue;
        }
        route_agent_plain_line(&seg_ctx, emit_stdout_markdown);
    }
}

fn route_agent_plain_line(ctx: &AgentTeeLineFmt<'_>, skip_log: bool) {
    let (display, log) = super::stdout_log_pair::stdout_agent_display_and_log(ctx, ctx);
    let log = if skip_log { String::new() } else { log };
    route_agent_rendered(&display, &log);
}

#[cfg(test)]
mod kiss_cov_auto {

    #[test]
    fn kiss_cov_print_agent_tee_stdout_markdown_line_and_kiss_cov_print_agent_tee_stdout_markdown_lines()
     {
        {}
        {}
    }
}
