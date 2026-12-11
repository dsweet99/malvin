use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::alnum_id::random_alnum;
use crate::pid_lock::{LockState, publish, reclaim_if_stale, release_if_held_by, with_dir_guard};
use crate::workspace::workspace_paths::malvin_user_home_root;

const NAMES_SUBDIR: &str = "names";
const AUTO_NAME_LEN: usize = 5;
const AUTO_NAME_MAX_DRAWS: usize = 16;

#[must_use]
pub fn names_registry_root() -> PathBuf {
    malvin_user_home_root().join(NAMES_SUBDIR)
}

#[must_use]
pub fn name_path(name: &str) -> PathBuf {
    names_registry_root().join(name)
}

pub use crate::pid_lock::parse_holder_pid;

pub fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("session name must not be empty".into());
    }
    if name.len() > 64 {
        return Err("session name must be at most 64 characters".into());
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(format!(
            "invalid session name {name:?}: must not contain path separators or .."
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!(
            "invalid session name {name:?}: use letters, digits, and . _ - only"
        ));
    }
    Ok(())
}

fn live_peer_error(name: &str, holder_pid: u32, path: &Path) -> String {
    format!(
        "session name {name:?} held by pid {holder_pid} at {}; another malvin process is already running with this name",
        path.display()
    )
}

fn reclaim_or_peer_error(name: &str, path: &Path) -> Result<LockState, String> {
    let self_pid = std::process::id();
    match reclaim_if_stale(path, self_pid, crate::agent_process::pid_alive) {
        LockState::Holder(pid) if pid != self_pid => Err(live_peer_error(name, pid, path)),
        state => Ok(state),
    }
}

pub fn clear_stale_name_file(name: &str) -> Result<(), String> {
    let path = name_path(name);
    with_dir_guard(&path, || reclaim_or_peer_error(name, &path).map(|_| ()))
}

fn write_holder_pid(path: &Path, pid: u32) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).truncate(true).open(path)?;
    writeln!(file, "{pid}")
}

fn try_acquire_name_lock(
    name: &str,
    write_holder: impl Fn(&Path) -> std::io::Result<()>,
) -> Result<SessionNameGuard, String> {
    let path = name_path(name);
    with_dir_guard(&path, || {
        if reclaim_or_peer_error(name, &path)? == LockState::Missing
            && publish(&path, &write_holder)?
        {
            return Ok(SessionNameGuard {
                name: name.to_string(),
            });
        }
        Err(format!(
            "session name {name:?} is already held at {}",
            path.display()
        ))
    })
}

fn lock_name_file(name: &str) -> Result<SessionNameGuard, String> {
    try_acquire_name_lock(name, |path| write_holder_pid(path, std::process::id()))
}

pub fn acquire_name(name: &str) -> Result<SessionNameGuard, String> {
    validate_name(name)?;
    lock_name_file(name)
}

#[cfg(test)]
pub(crate) fn acquire_name_with_write(
    name: &str,
    write: impl Fn(&Path) -> std::io::Result<()>,
) -> Result<SessionNameGuard, String> {
    validate_name(name)?;
    try_acquire_name_lock(name, write)
}

pub fn generate_auto_name_with(
    mut draw: impl FnMut(usize) -> String,
) -> Result<(String, SessionNameGuard), String> {
    for draw_index in 0..AUTO_NAME_MAX_DRAWS {
        let name = draw(draw_index);
        if clear_stale_name_file(&name).is_err() {
            continue;
        }
        if let Ok(guard) = lock_name_file(&name) {
            return Ok((name, guard));
        }
    }
    Err("failed to allocate a unique auto-generated session name after 16 attempts; retry".into())
}

pub fn generate_auto_name() -> Result<(String, SessionNameGuard), String> {
    generate_auto_name_with(|_| random_alnum(AUTO_NAME_LEN))
}

pub fn acquire_session_name(opt_name: Option<&str>) -> Result<(String, SessionNameGuard), String> {
    opt_name.map_or_else(generate_auto_name, |name| {
        acquire_name(name).map(|guard| (name.to_string(), guard))
    })
}

pub fn release_name(name: &str) {
    release_if_held_by(&name_path(name), std::process::id());
}

pub fn assert_no_peer_name_lock(name: &str) -> Result<(), String> {
    clear_stale_name_file(name)
}

#[derive(Debug)]
pub struct SessionNameGuard {
    name: String,
}

impl SessionNameGuard {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for SessionNameGuard {
    fn drop(&mut self) {
        release_name(&self.name);
    }
}

#[cfg(test)]
mod tests;
