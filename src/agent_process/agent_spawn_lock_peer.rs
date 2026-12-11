use std::path::Path;

use super::agent_spawn_lock::{active_agent_lock_slot, agent_spawn_lock_path};
use crate::pid_lock::{LockState, read_lock_state, remove_lock_path, with_dir_guard};

pub fn assert_no_peer_agent_spawn_lock(work_dir: &Path) -> Result<(), String> {
    assert_no_peer_agent_spawn_lock_for_slot(work_dir, &active_agent_lock_slot())
}

pub fn assert_no_peer_agent_spawn_lock_for_slot(work_dir: &Path, slot: &str) -> Result<(), String> {
    let path = agent_spawn_lock_path(work_dir, slot);
    if read_lock_state(&path) == LockState::Missing {
        return Ok(());
    }
    with_dir_guard(&path, || {
        let self_pid = std::process::id();
        match read_lock_state(&path) {
            LockState::Missing => Ok(()),
            LockState::Holder(pid) if pid == self_pid => Ok(()),
            LockState::Holder(pid) if crate::agent_process::pid_alive(pid) => {
                if crate::agent_process::is_ancestor_pid(pid, self_pid) {
                    return Ok(());
                }
                Err(format!(
                    "ACP spawn lock held by pid {pid} at {}; another malvin session cannot spawn another agent on this lock slot while it is active in this workspace",
                    path.display()
                ))
            }
            LockState::Invalid | LockState::Holder(_) => {
                remove_lock_path(&path);
                Ok(())
            }
        }
    })
}
