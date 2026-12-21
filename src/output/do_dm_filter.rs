#[cfg(test)]
use super::stdout_mode::set_stdout_mode;
use super::stdout_mode::{StdoutMode, StdoutModeGuard, enter_stdout_mode};

pub fn enter_dm_only_stdout_mode(markdown: bool) -> StdoutModeGuard {
    enter_stdout_mode(StdoutMode::DmOnly { markdown })
}

#[cfg(test)]
pub fn set_do_dm_stdout_mode(enabled: bool) {
    set_stdout_mode(if enabled {
        StdoutMode::DmOnly { markdown: false }
    } else {
        StdoutMode::Normal
    });
}

pub fn feed_do_dm_reply(reply: &str) {
    if !super::stdout_mode::do_dm_stdout_mode() {
        return;
    }
    for body in super::dm_attachment::direct_message_bodies(reply) {
        super::do_dm_emit::emit_do_dm_body(&body);
    }
}

#[cfg(test)]
#[path = "do_dm_filter_tests.rs"]
mod tests;
