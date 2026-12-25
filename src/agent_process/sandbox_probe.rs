use std::collections::HashSet;

use crate::agent_process::process_group_rss::MemorySample;
#[cfg(unix)]
use crate::agent_process::process_group_rss::pids_sandbox_sample;
#[cfg(unix)]
use crate::agent_process::sandbox_monitor_pids;
#[cfg(unix)]
use crate::agent_process::{
    unix_process_group_kill_targets::{kill_targets_among, refresh_session_spawn_affiliation_from},
    unix_process_group_ps::list_proc_rows,
};

#[must_use]
pub fn malvin_session_rss_bytes(
    agent_pgid: Option<u32>,
    session_baseline: &HashSet<u32>,
) -> Option<u64> {
    malvin_session_memory_sample(agent_pgid, session_baseline).map(|sample| sample.bytes)
}

#[must_use]
pub fn malvin_session_memory_sample(
    agent_pgid: Option<u32>,
    session_baseline: &HashSet<u32>,
) -> Option<MemorySample> {
    let pids = sandbox_monitor_pids(agent_pgid, session_baseline);
    pids_sandbox_sample(&pids)
}

pub(crate) fn sandbox_still_alive(
    agent_pgid: Option<u32>,
    session_baseline: &HashSet<u32>,
) -> bool {
    let rows = list_proc_rows().unwrap_or_default();
    refresh_session_spawn_affiliation_from(&rows, agent_pgid, session_baseline);
    kill_targets_among(&rows, agent_pgid, Some(session_baseline))
        .into_iter()
        .any(crate::agent_process::pid_alive)
}

#[cfg(all(test, unix))]
#[path = "sandbox_probe_tests.rs"]
mod sandbox_probe_tests;
