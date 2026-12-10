use crate::sync_recover::MutexExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::agent_process::agent_spawn_sweep::{
    agent_spawn_chamber_dir, ensure_agent_spawn_chamber_gitignore,
};

pub(crate) use super::agent_spawn_lock_peer;
pub(crate) use super::agent_spawn_lock_probe;

pub use agent_spawn_lock_peer::{
    assert_no_peer_agent_spawn_lock, assert_no_peer_agent_spawn_lock_for_slot,
};
use agent_spawn_lock_probe::{
    IN_PROCESS_AGENT_LOCK_SLOTS, LockProbe, probe_existing_agent_spawn_lock,
};

static ACTIVE_AGENT_LOCK_SLOT: Mutex<Option<String>> = Mutex::new(None);

pub fn set_active_agent_lock_slot(slot: String) {
    *ACTIVE_AGENT_LOCK_SLOT.lock_recover() = Some(slot);
}

#[must_use]
pub fn active_agent_lock_slot() -> String {
    ACTIVE_AGENT_LOCK_SLOT
        .lock_recover()
        .clone()
        .unwrap_or_else(|| format!("pid{}", std::process::id()))
}

#[must_use]
pub(crate) fn agent_spawn_lock_path(work_dir: &Path, slot: &str) -> PathBuf {
    agent_spawn_chamber_dir(work_dir).join(format!("{slot}.lock"))
}

pub(crate) fn acquire_agent_spawn_lock(work_dir: &Path) -> Result<(), String> {
    acquire_agent_spawn_lock_for_slot(work_dir, &active_agent_lock_slot())
}

fn register_in_process_lock(slot: &str) {
    IN_PROCESS_AGENT_LOCK_SLOTS
        .lock_recover()
        .insert(slot.to_string(), std::thread::current().id());
}

fn try_create_lock_file(path: &Path, slot: &str, self_pid: u32) -> Result<Option<()>, String> {
    if crate::atomic_file::publish_pid_file(path, self_pid).map_err(|e| e.to_string())? {
        register_in_process_lock(slot);
        Ok(Some(()))
    } else {
        Ok(None)
    }
}

pub fn acquire_agent_spawn_lock_for_slot(work_dir: &Path, slot: &str) -> Result<(), String> {
    let path = agent_spawn_lock_path(work_dir, slot);
    let self_pid = std::process::id();
    let chamber = agent_spawn_chamber_dir(work_dir);
    std::fs::create_dir_all(&chamber).map_err(|e| e.to_string())?;
    ensure_agent_spawn_chamber_gitignore(&chamber)?;

    crate::pid_lock::with_dir_guard(&path, || {
        match probe_existing_agent_spawn_lock(&path, slot, self_pid) {
            LockProbe::Held => return Ok(()),
            LockProbe::Busy(err) => return Err(err),
            LockProbe::Stale => crate::pid_lock::remove_lock_path(&path),
            LockProbe::Missing => {}
        }
        if try_create_lock_file(&path, slot, self_pid)?.is_some() {
            return Ok(());
        }
        Err(format!(
            "ACP spawn lock busy at {}; another malvin session cannot spawn another agent on this lock slot while it is active in this workspace",
            path.display()
        ))
    })
}

pub fn release_agent_spawn_lock(work_dir: &Path, slot: &str) {
    IN_PROCESS_AGENT_LOCK_SLOTS.lock_recover().remove(slot);
    crate::pid_lock::release_if_held_by(&agent_spawn_lock_path(work_dir, slot), std::process::id());
}

#[cfg(unix)]
pub fn wait_for_dir_entry_count(dir: &Path, count: usize) {
    const WAIT: std::time::Duration = std::time::Duration::from_secs(30);
    const POLL: std::time::Duration = std::time::Duration::from_millis(20);
    crate::poll_until::poll_until(WAIT, POLL, || {
        (std::fs::read_dir(dir).map_or(0, std::iter::Iterator::count) >= count).then_some(())
    })
    .unwrap_or_else(|_| panic!("{} never held {count} entries", dir.display()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};

    fn spawn_concurrent_acquire(
        barrier: Arc<Barrier>,
        work_path: PathBuf,
        slot: &'static str,
    ) -> std::thread::JoinHandle<Result<(), String>> {
        std::thread::spawn(move || {
            barrier.wait();
            acquire_agent_spawn_lock_for_slot(&work_path, slot)
        })
    }

    #[cfg(unix)]
    #[test]
    fn agent_spawn_lock_round_trip() {
        crate::test_support::test_utils::with_isolated_home(|work| {
            let slot = "testslot";
            let lock = agent_spawn_lock_path(work, slot);
            acquire_agent_spawn_lock_for_slot(work, slot).expect("acquire");
            assert!(lock.is_file());
            assert_no_peer_agent_spawn_lock_for_slot(work, slot).expect("self holder");
            release_agent_spawn_lock(work, slot);
            assert!(!lock.exists());
        });
    }

    #[test]
    fn set_active_agent_lock_slot_used_by_assert_no_peer() {
        set_active_agent_lock_slot("unitslot".into());
        assert_eq!(active_agent_lock_slot(), "unitslot");
        crate::test_support::test_utils::with_isolated_home(|work| {
            assert_no_peer_agent_spawn_lock(work).expect("no lock file yet");
            acquire_agent_spawn_lock(work).expect("acquire via active slot");
            assert_no_peer_agent_spawn_lock(work).expect("self holder");
            release_agent_spawn_lock(work, "unitslot");
        });
    }

    #[test]
    fn different_agent_lock_slots_do_not_block_each_other() {
        crate::test_support::test_utils::with_isolated_home(|work| {
            acquire_agent_spawn_lock_for_slot(work, "alpha").expect("alpha");
            assert_no_peer_agent_spawn_lock_for_slot(work, "beta").expect("beta slot free");
            acquire_agent_spawn_lock_for_slot(work, "beta").expect("beta acquire");
            release_agent_spawn_lock(work, "alpha");
            release_agent_spawn_lock(work, "beta");
        });
    }

    #[test]
    fn acquire_creates_chamber_gitignore() {
        crate::test_support::test_utils::with_isolated_home(|work| {
            acquire_agent_spawn_lock_for_slot(work, "chamber").expect("acquire");
            let gitignore = agent_spawn_chamber_dir(work).join(".gitignore");
            assert!(gitignore.is_file(), "chamber .gitignore should exist");
            assert_eq!(
                std::fs::read_to_string(&gitignore).expect("read"),
                crate::agent_process::agent_spawn_sweep::AGENT_SPAWN_CHAMBER_GITIGNORE
            );
            release_agent_spawn_lock(work, "chamber");
        });
    }

    #[cfg(unix)]
    #[test]
    fn agent_spawn_lock_descendant_probe_from_env() {
        let Some(work) = std::env::var_os("MALVIN_ACP_LOCK_DESCENDANT_PROBE") else {
            return;
        };
        let work = Path::new(&work);
        let parent_slot = std::env::var("MALVIN_ACP_LOCK_PARENT_SLOT")
            .unwrap_or_else(|_| format!("pid{}", std::process::id()));
        assert_no_peer_agent_spawn_lock_for_slot(work, &parent_slot).expect("descendant must pass");
        acquire_agent_spawn_lock_for_slot(work, &parent_slot).expect("descendant acquire");
        release_agent_spawn_lock(work, &parent_slot);
    }

    #[cfg(unix)]
    #[test]
    fn agent_spawn_lock_toctou_probe_from_env() {
        let Some(work) = std::env::var_os("MALVIN_ACP_LOCK_TOCTOU_PROBE") else {
            return;
        };
        let work = Path::new(&work);
        let slot =
            std::env::var("MALVIN_ACP_LOCK_TOCTOU_SLOT").unwrap_or_else(|_| "lock_toctou".into());
        let ready_dir = std::env::var("MALVIN_ACP_LOCK_TOCTOU_READY_DIR").expect("ready dir");
        let ready_dir = Path::new(&ready_dir);
        std::fs::create_dir_all(ready_dir).expect("ready dir");
        std::fs::write(ready_dir.join(std::process::id().to_string()), b"1").expect("ready");
        wait_for_dir_entry_count(ready_dir, 2);
        acquire_agent_spawn_lock_for_slot(work, &slot).expect("child acquire");
        release_agent_spawn_lock(work, &slot);
    }

    #[test]
    fn agent_spawn_lock_toctou_rejects_concurrent_acquire() {
        crate::test_support::test_utils::with_isolated_home(|work| {
            let slot = "lock_toctou";
            let barrier = Arc::new(Barrier::new(2));
            let work_path = work.to_path_buf();
            let t0 = spawn_concurrent_acquire(Arc::clone(&barrier), work_path.clone(), slot);
            let t1 = spawn_concurrent_acquire(barrier, work_path, slot);
            let r0 = t0.join().expect("thread 0");
            let r1 = t1.join().expect("thread 1");
            let successes = usize::from(r0.is_ok()) + usize::from(r1.is_ok());
            assert_eq!(
                successes, 1,
                "exactly one concurrent acquire must succeed: {r0:?} {r1:?}"
            );
            release_agent_spawn_lock(work, slot);
        });
    }

    #[test]
    fn concurrent_acquire_from_a_stale_lock_admits_one() {
        crate::test_support::test_utils::with_isolated_home(|work| {
            let slot = "stale_race";
            let path = agent_spawn_lock_path(work, slot);
            std::fs::create_dir_all(path.parent().expect("chamber")).expect("mkdir");
            std::fs::write(&path, "999999999\n").expect("stale lock");
            let barrier = Arc::new(Barrier::new(2));
            let t0 = spawn_concurrent_acquire(Arc::clone(&barrier), work.to_path_buf(), slot);
            let t1 = spawn_concurrent_acquire(barrier, work.to_path_buf(), slot);
            let (r0, r1) = (t0.join().expect("t0"), t1.join().expect("t1"));
            assert_eq!(
                usize::from(r0.is_ok()) + usize::from(r1.is_ok()),
                1,
                "{r0:?} {r1:?}"
            );
            release_agent_spawn_lock(work, slot);
        });
    }
}
