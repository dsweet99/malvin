pub(crate) use super::stdout_emit::emit_stdout_rendered_immediate;
#[cfg(test)]
pub(crate) use super::stdout_heartbeat::write_heartbeat_log_line;

pub(crate) fn route_stdout_rendered_line(display: &str, log: &str) {
    super::stdout_heartbeat::maybe_emit_stdout_heartbeat();
    emit_stdout_rendered_immediate(display, log);
}

pub(crate) fn print_stdout_rendered_line(display: &str, log: &str) {
    route_stdout_rendered_line(display, log);
}
