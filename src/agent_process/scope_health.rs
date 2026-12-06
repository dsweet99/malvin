use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::warn;

static DEMOTED: AtomicBool = AtomicBool::new(false);

#[must_use]
pub(crate) fn scope_support_demoted() -> bool {
    DEMOTED.load(Ordering::Relaxed)
}

pub(crate) fn demote_scope_support(reason: &str) {
    if !DEMOTED.swap(true, Ordering::Relaxed) {
        warn!(
            reason,
            "systemd user scopes stopped working; agent sessions now use process-group containment"
        );
    }
}

#[must_use]
pub(crate) fn user_manager_socket() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?;
    Some(Path::new(&runtime).join("systemd/private"))
}

#[must_use]
pub(crate) fn socket_answers(path: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::net::UnixStream::connect(path).is_ok()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        true
    }
}

#[must_use]
pub(crate) fn user_manager_answers() -> bool {
    user_manager_socket().is_none_or(|path| socket_answers(&path))
}

pub(crate) fn scope_manager_alive_with(
    socket_answers: impl FnOnce() -> bool,
    probe: impl FnOnce() -> Result<(), String>,
) -> bool {
    if socket_answers() {
        return true;
    }
    match probe() {
        Ok(()) => true,
        Err(error) => {
            demote_scope_support(&error);
            false
        }
    }
}

#[must_use]
pub(crate) fn proc_stat_state(stat: &str) -> Option<char> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.trim_start().chars().next()
}

#[must_use]
pub(crate) fn pid_has_exited(pid: u32) -> bool {
    if i32::try_from(pid).is_err() {
        return true;
    }
    if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        return proc_stat_state(&stat).is_none_or(|state| matches!(state, 'Z' | 'X' | 'x'));
    }
    let health = crate::agent_process::child_health::sample_child_health(pid);
    !health.exists
        || health.zombie
        || health
            .state_hint
            .is_some_and(|state| matches!(state, 'Z' | 'X' | 'x'))
}

#[cfg(test)]
#[path = "scope_health_tests.rs"]
mod scope_health_tests;
