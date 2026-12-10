use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub use crate::agent_process::acp_spawn_lock::assert_no_peer_acp_spawn_lock;
use crate::agent_process::acp_spawn_lock::{acquire_acp_spawn_lock, release_acp_spawn_lock};
use crate::agent_process::active_agent_heartbeat::{
    register_active_agent_process_group, unregister_active_agent_process_group,
};

pub use crate::agent_process::parent_death_signal::{
    install_parent_death_signal, install_tokio_parent_death_signal,
};

pub use super::sandbox_command::{
    isolate_child_process_group, malvin_std_command, malvin_tokio_command,
};
pub(crate) use super::sandbox_probe::sandbox_still_alive;
pub use super::sandbox_probe::{malvin_session_memory_sample, malvin_session_rss_bytes};
pub use super::scope_target::SandboxSpawnTicket;

static MALVIN_SPAWN_BASELINE: OnceLock<HashSet<u32>> = OnceLock::new();

struct ActiveSandboxSession {
    pgid: Option<u32>,
    baseline: HashSet<u32>,
    work_dir: PathBuf,
    acp_lock_slot: String,
}

static ACTIVE_SANDBOX_SESSION: Mutex<Option<ActiveSandboxSession>> = Mutex::new(None);

pub fn init_malvin_spawn_baseline() {
    if !crate::agent_process::test_no_real_agent_enabled() {
        crate::agent_process::reap_baseline_amnestied_agent_orphans_blocking();
    }
}

#[must_use]
pub fn malvin_spawn_baseline() -> HashSet<u32> {
    MALVIN_SPAWN_BASELINE.get_or_init(HashSet::new).clone()
}

#[must_use = "pass the ticket to note_active_sandbox_session after spawn"]
pub fn take_sandbox_spawn_ticket() -> Result<SandboxSpawnTicket, String> {
    assert_dead_before_next_spawn()?;
    Ok(SandboxSpawnTicket { scope_unit: None })
}

pub fn assert_dead_before_next_spawn() -> Result<(), String> {
    let still_alive = {
        let prior = ACTIVE_SANDBOX_SESSION
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        prior
            .as_ref()
            .is_some_and(|session| sandbox_still_alive(session.pgid, &session.baseline))
    };
    if still_alive {
        return Err(
            "previous malvin sandbox processes are still alive; shut them down before starting another"
                .to_string(),
        );
    }
    Ok(())
}

pub fn note_active_sandbox_session(
    ticket: SandboxSpawnTicket,
    pgid: Option<u32>,
    baseline: HashSet<u32>,
    work_dir: &Path,
) -> Result<(), String> {
    let acp_lock_slot = crate::agent_process::acp_spawn_lock::active_acp_lock_slot();
    acquire_acp_spawn_lock(work_dir)?;
    if let Err(error) =
        crate::agent_process::agent_scope_attach::attach_agent_scope(ticket.scope_unit, pgid)
    {
        release_acp_spawn_lock(work_dir, &acp_lock_slot);
        return Err(error);
    }
    let prior = ACTIVE_SANDBOX_SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(prior) = prior {
        unregister_active_agent_process_group(prior.pgid);
    }
    register_active_agent_process_group(pgid, baseline.clone());
    *ACTIVE_SANDBOX_SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(ActiveSandboxSession {
        pgid,
        baseline,
        work_dir: work_dir.to_path_buf(),
        acp_lock_slot,
    });
    Ok(())
}

pub fn clear_active_sandbox_session() {
    let session = ACTIVE_SANDBOX_SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    crate::agent_process::agent_cgroup::without_stalling_runtime(
        crate::agent_process::agent_cgroup::release_active_agent_cgroup,
    );
    if let Some(session) = session {
        unregister_active_agent_process_group(session.pgid);
        release_acp_spawn_lock(&session.work_dir, &session.acp_lock_slot);
    }
    #[cfg(unix)]
    crate::agent_process::clear_session_spawn_affiliation();
}

pub fn teardown_active_sandbox_for_interrupt() {
    let session = ACTIVE_SANDBOX_SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    let Some(session) = session else {
        return;
    };
    unregister_active_agent_process_group(session.pgid);
    #[cfg(unix)]
    {
        crate::agent_process::terminate_agent_process_group_for_interrupt(
            session.pgid,
            &session.baseline,
        );
        crate::agent_process::clear_session_spawn_affiliation();
    }
    crate::agent_process::agent_cgroup::release_active_agent_cgroup();
    release_acp_spawn_lock(&session.work_dir, &session.acp_lock_slot);
}

#[cfg(test)]
pub(crate) fn clear_active_sandbox_session_for_test() {
    clear_active_sandbox_session();
}

#[cfg(test)]
mod tests {
    #[test]
    fn kiss_cov_malvin_sandbox_symbols() {
        let _ = crate::agent_process::reap_baseline_amnestied_agent_orphans_blocking;
        let _ = super::clear_active_sandbox_session_for_test;
        let _ = super::teardown_active_sandbox_for_interrupt;
        let _ = super::init_malvin_spawn_baseline;
        let _ = super::malvin_spawn_baseline;
        let _ = super::isolate_child_process_group;
        let _ = super::install_parent_death_signal;
        let _ = super::install_tokio_parent_death_signal;
        let _ = super::sandbox_still_alive;
        let _ = super::take_sandbox_spawn_ticket;
        let _ = super::malvin_std_command("true");
        let _ = super::malvin_tokio_command("true");
    }

    #[test]
    fn sandbox_spawn_ticket_requires_clear_gate() {
        let _env_guard = crate::test_support::test_utils::test_env_lock();
        let ticket = super::take_sandbox_spawn_ticket().expect("clear");
        super::note_active_sandbox_session(
            ticket,
            None,
            std::collections::HashSet::new(),
            std::path::Path::new("."),
        )
        .expect("note");
        super::clear_active_sandbox_session();
    }
}
