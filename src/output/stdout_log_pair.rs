use super::{
    agent_tee_markdown::agent_rendered_markup_payload, format_heartbeat_stdout_ansi,
    format_line_stdout, format_line_stdout_ansi, format_who_tag_delim, format_who_tag_prefix,
    stderr_use_color, stdout_use_color, timestamp_now_string, who_tag_ansi,
};

use crate::ansi_strip::strip_ansi_escapes;
use crate::output::WHO_B;
use crate::terminal_palette::{ANSI_DIM, ANSI_RESET};
use crate::time_format::HEARTBEAT_FIELD_SEPARATOR;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AgentTeeDirection {
    ToAgent,
    FromAgent,
}

pub struct AgentTeeLineFmt<'a> {
    pub ts: &'a str,
    pub direction: AgentTeeDirection,
    pub who: &'a str,
    pub line: &'a str,
    pub dim_payload: bool,
}

pub(crate) fn resolve_log_timestamp(ts: Option<&str>) -> String {
    ts.map_or_else(timestamp_now_string, str::to_string)
}

pub(crate) fn tagged_log_line(ts: &str, who: &str, payload: &str) -> String {
    format!("{ts} {}{payload}", format_who_tag_delim(who))
}

#[cfg(test)]
pub(crate) fn tagged_display_line_with_timestamp_ansi(
    ts: &str,
    who: &str,
    payload: &str,
) -> String {
    let prefix = format_who_tag_prefix(who);
    let tag_color = who_tag_ansi(who);
    format!("{ANSI_DIM}{ts}{ANSI_RESET} {tag_color}{prefix}{ANSI_RESET}{payload}")
}

pub(crate) fn stdout_tagged_display_and_log_line(
    who: &str,
    payload: &str,
    ts: Option<&str>,
) -> (String, String) {
    tagged_display_and_log_line(who, payload, ts, stdout_use_color())
}

pub(crate) fn stdout_heartbeat_display_and_log_line(
    who: &str,
    payload: &str,
    ts: Option<&str>,
) -> (String, String) {
    heartbeat_display_and_log_line(who, payload, ts, stdout_use_color())
}

#[cfg(test)]
pub(crate) fn heartbeat_display_and_log_line_for_color(
    who: &str,
    payload: &str,
    ts: Option<&str>,
    use_color: bool,
) -> (String, String) {
    heartbeat_display_and_log_line(who, payload, ts, use_color)
}

#[cfg(test)]
pub(crate) fn tagged_display_and_log_line_for_color(
    who: &str,
    payload: &str,
    ts: Option<&str>,
    use_color: bool,
) -> (String, String) {
    tagged_display_and_log_line(who, payload, ts, use_color)
}

pub(crate) fn stderr_tagged_display_and_log_line(
    who: &str,
    payload: &str,
    ts: Option<&str>,
) -> (String, String) {
    tagged_display_and_log_line(who, payload, ts, stderr_use_color())
}

#[derive(Copy, Clone)]
pub(crate) enum TaggedDisplayStyle {
    Plain,
    Ansi,
    HeartbeatAnsi,
}

pub(crate) fn tagged_stdout_display(who: &str, payload: &str, style: TaggedDisplayStyle) -> String {
    match style {
        TaggedDisplayStyle::Plain => format_line_stdout(who, payload),
        TaggedDisplayStyle::Ansi => format_line_stdout_ansi(who, payload),
        TaggedDisplayStyle::HeartbeatAnsi => format_heartbeat_stdout_ansi(who, payload),
    }
}

macro_rules! tagged_log_pair {
    ($who:expr, $payload:expr, $ts:expr, $style:expr) => {{
        let ts = resolve_log_timestamp($ts);
        let log = tagged_log_line(&ts, $who, $payload);
        (tagged_stdout_display($who, $payload, $style), log)
    }};
}

pub(crate) fn tagged_display_and_log_line(
    who: &str,
    payload: &str,
    ts: Option<&str>,
    use_color: bool,
) -> (String, String) {
    let style = if use_color {
        TaggedDisplayStyle::Ansi
    } else {
        TaggedDisplayStyle::Plain
    };
    tagged_log_pair!(who, payload, ts, style)
}

pub(crate) fn heartbeat_shown_payload(payload: &str, emoji: Option<&str>) -> String {
    match emoji {
        Some(emoji) if crate::time_format::heartbeat_payload_has_wall_clock_prefix(payload) => {
            payload.replacen(HEARTBEAT_FIELD_SEPARATOR, &format!(" {emoji} "), 1)
        }
        _ => payload.to_string(),
    }
}

pub(crate) fn heartbeat_display_and_log_line(
    who: &str,
    payload: &str,
    ts: Option<&str>,
    use_color: bool,
) -> (String, String) {
    let style = if use_color {
        TaggedDisplayStyle::HeartbeatAnsi
    } else {
        TaggedDisplayStyle::Plain
    };
    let stamped = resolve_log_timestamp(ts);
    let log = tagged_log_line(&stamped, who, payload);
    let emoji = if use_color {
        crate::holidays::random_celebration_emoji(chrono::Local::now().date_naive())
    } else {
        None
    };
    let shown = heartbeat_shown_payload(payload, emoji);
    (tagged_stdout_display(who, &shown, style), log)
}

pub(crate) fn stdout_raw_display_and_log_line(line: &str, ts: Option<&str>) -> (String, String) {
    let ts = resolve_log_timestamp(ts);
    (line.to_string(), format!("{ts} {line}"))
}

pub(crate) fn agent_bracket_color(who: &str) -> &'static str {
    who_tag_ansi(who)
}

pub(crate) fn agent_from_agent_payload(
    ctx: &AgentTeeLineFmt<'_>,
    payload: &str,
    use_color: bool,
) -> String {
    if !use_color || ctx.dim_payload || ctx.direction != AgentTeeDirection::FromAgent {
        return payload.to_string();
    }
    agent_rendered_markup_payload(payload)
}

pub(crate) fn agent_bracket_payload(ctx: &AgentTeeLineFmt<'_>) -> String {
    let prefix = format_who_tag_prefix(ctx.who);
    if ctx.who == WHO_B {
        return format!("{ANSI_DIM}{prefix}{}{ANSI_RESET}", ctx.line);
    }
    let bracket = agent_bracket_color(ctx.who);
    if ctx.dim_payload {
        format!(
            "{bracket}{prefix}{ANSI_RESET}{ANSI_DIM}{}{ANSI_RESET}",
            ctx.line
        )
    } else if ctx.direction == AgentTeeDirection::FromAgent {
        format!(
            "{bracket}{prefix}{ANSI_RESET}{}",
            agent_from_agent_payload(ctx, ctx.line, true)
        )
    } else {
        format!("{bracket}{prefix}{ANSI_RESET}{}", ctx.line)
    }
}

pub fn format_line_agent_ansi_payload(ctx: &AgentTeeLineFmt<'_>) -> String {
    agent_bracket_payload(ctx)
}

pub fn agent_tee_display_line(ctx: &AgentTeeLineFmt<'_>) -> String {
    if stdout_use_color() {
        format_line_agent_ansi_payload(ctx)
    } else {
        format_line_stdout(ctx.who, ctx.line)
    }
}

pub fn agent_tee_log_line(ctx: &AgentTeeLineFmt<'_>) -> String {
    tagged_log_line(ctx.ts, ctx.who, ctx.line)
}

pub(crate) fn agent_tee_payload_prefix(ctx: &AgentTeeLineFmt<'_>) -> String {
    let empty = AgentTeeLineFmt {
        ts: ctx.ts,
        direction: ctx.direction,
        who: ctx.who,
        line: "",
        dim_payload: ctx.dim_payload,
    };
    agent_tee_display_line(&empty)
}

pub(crate) fn agent_tee_log_prefix(ctx: &AgentTeeLineFmt<'_>) -> String {
    tagged_log_line(ctx.ts, ctx.who, "")
}

pub(crate) fn agent_tee_payload_prefix_width(prefix: &str) -> usize {
    strip_ansi_escapes(prefix).width()
}

pub(crate) fn stdout_agent_display_and_log(
    display: &AgentTeeLineFmt<'_>,
    log: &AgentTeeLineFmt<'_>,
) -> (String, String) {
    let log_line = agent_tee_log_line(log);
    if display.direction == AgentTeeDirection::ToAgent {
        return (String::new(), log_line);
    }
    (agent_tee_display_line(display), log_line)
}

pub(crate) fn stdout_agent_prefix_rendered_line(
    ctx: &AgentTeeLineFmt<'_>,
    rendered_payload: &str,
) -> (String, String) {
    let display_payload = agent_from_agent_payload(ctx, rendered_payload, stdout_use_color());
    (
        format!("{}{display_payload}", agent_tee_payload_prefix(ctx)),
        format!("{}{rendered_payload}", agent_tee_log_prefix(ctx)),
    )
}
