
use std::path::{Path, PathBuf};

const GUARD_FILE: &str = ".pid_lock_guard";

#[must_use]
pub fn parse_holder_pid(contents: &str) -> Option<u32> {
    contents.trim().parse::<u32>().ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockState {
    Missing,
    Invalid,
    Holder(u32),
}

#[must_use]
pub(crate) fn read_lock_state(path: &Path) -> LockState {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return LockState::Missing;
    };
    if !metadata.is_file() {
        return LockState::Invalid;
    }
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| parse_holder_pid(&text))
        .map_or(LockState::Invalid, LockState::Holder)
}

#[must_use]
pub(crate) fn live_holder(path: &Path) -> Option<u32> {
    match read_lock_state(path) {
        LockState::Holder(pid) if crate::agent_process::pid_alive(pid) => Some(pid),
        _ => None,
    }
}

fn guard_path(lock: &Path) -> PathBuf {
    lock.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .join(GUARD_FILE)
}

pub(crate) fn with_dir_guard<T>(
    lock: &Path,
    body: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let guard = guard_path(lock);
    if let Some(dir) = guard.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&guard)
        .map_err(|e| format!("cannot open {}: {e}", guard.display()))?;
    file.lock()
        .map_err(|e| format!("cannot lock {}: {e}", guard.display()))?;
    let result = body();
    drop(file);
    result
}

pub(crate) fn remove_lock_path(path: &Path) {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => {
            let _ = std::fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = std::fs::remove_file(path);
        }
        Err(_) => {}
    }
}

pub(crate) fn reclaim_if_stale(
    path: &Path,
    self_pid: u32,
    alive: impl Fn(u32) -> bool,
) -> LockState {
    match read_lock_state(path) {
        LockState::Invalid => {
            remove_lock_path(path);
            LockState::Missing
        }
        LockState::Holder(pid) if pid != self_pid && !alive(pid) => {
            remove_lock_path(path);
            LockState::Missing
        }
        state => state,
    }
}

pub(crate) fn publish(
    path: &Path,
    fill: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<bool, String> {
    crate::atomic_file::publish_new_file(path, fill)
        .map_err(|e| format!("lock {}: {e}", path.display()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Acquire {
    Acquired,
    HeldBy(u32),
}

pub(crate) fn try_acquire_as(
    path: &Path,
    self_pid: u32,
    alive: impl Fn(u32) -> bool,
) -> Result<Acquire, String> {
    with_dir_guard(path, || {
        if let LockState::Holder(pid) = reclaim_if_stale(path, self_pid, &alive) {
            return Ok(Acquire::HeldBy(pid));
        }
        if publish(path, |tmp| std::fs::write(tmp, format!("{self_pid}\n")))? {
            Ok(Acquire::Acquired)
        } else {
            Ok(read_lock_state(path).holder().map_or(Acquire::HeldBy(0), Acquire::HeldBy))
        }
    })
}

pub(crate) fn try_acquire(path: &Path) -> Result<Acquire, String> {
    try_acquire_as(path, std::process::id(), crate::agent_process::pid_alive)
}

pub(crate) fn release_if_held_by(path: &Path, pid: u32) {
    let _ = with_dir_guard(path, || {
        if read_lock_state(path) == LockState::Holder(pid) {
            let _ = std::fs::remove_file(path);
        }
        Ok(())
    });
}

impl LockState {
    #[must_use]
    pub(crate) const fn holder(self) -> Option<u32> {
        match self {
            Self::Holder(pid) => Some(pid),
            Self::Missing | Self::Invalid => None,
        }
    }
}

#[cfg(test)]
#[path = "pid_lock_tests.rs"]
mod tests;
