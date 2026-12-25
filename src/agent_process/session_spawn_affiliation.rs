use crate::sync_recover::MutexExt;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

#[cfg(any(test, debug_assertions))]
use crate::agent_process::unix_process_group_ps::list_proc_rows;
use crate::agent_process::unix_process_group_ps::{INIT_PID, ProcRow};

static FIRST_SEEN_PPID: LazyLock<Mutex<HashMap<u32, u32>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static AFFILIATED_PIDS: LazyLock<Mutex<HashSet<u32>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

pub(crate) fn clear_session_spawn_affiliation() {
    FIRST_SEEN_PPID.lock_recover().clear();
    AFFILIATED_PIDS.lock_recover().clear();
}

#[cfg(test)]
pub(crate) fn clear_session_spawn_affiliation_for_test() {
    clear_session_spawn_affiliation();
}

#[cfg(any(test, debug_assertions))]
pub(crate) fn refresh_session_spawn_affiliation(agent_pgid: Option<u32>, baseline: &HashSet<u32>) {
    refresh_session_spawn_affiliation_from(
        &list_proc_rows().unwrap_or_default(),
        agent_pgid,
        baseline,
    );
}

pub(crate) fn refresh_session_spawn_affiliation_from(
    rows: &[ProcRow],
    agent_pgid: Option<u32>,
    baseline: &HashSet<u32>,
) {
    let mut first_seen = FIRST_SEEN_PPID.lock_recover();
    for row in rows {
        if baseline.contains(&row.pid) {
            continue;
        }
        match first_seen.entry(row.pid) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(row.ppid);
            }
            std::collections::hash_map::Entry::Occupied(mut slot) => {
                if *slot.get() == INIT_PID && row.ppid != INIT_PID && row.ppid != row.pid {
                    slot.insert(row.ppid);
                }
            }
        }
    }
    let first_seen_snapshot = first_seen.clone();
    drop(first_seen);

    let mut affiliated = AFFILIATED_PIDS.lock_recover();
    for (&pid, &ppid_at_first) in &first_seen_snapshot {
        if affiliated.contains(&pid) {
            continue;
        }
        let ctx = AffiliationCtx {
            rows,
            agent_pgid,
            baseline,
            first_seen: &first_seen_snapshot,
        };
        if pid_is_session_affiliated_impl(pid, ppid_at_first, &ctx) {
            affiliated.insert(pid);
        }
    }
}

#[cfg(test)]
pub(crate) struct AffiliationCtx<'a> {
    pub(crate) rows: &'a [ProcRow],
    pub(crate) agent_pgid: Option<u32>,
    pub(crate) baseline: &'a HashSet<u32>,
    pub(crate) first_seen: &'a HashMap<u32, u32>,
}

#[cfg(not(test))]
struct AffiliationCtx<'a> {
    rows: &'a [ProcRow],
    agent_pgid: Option<u32>,
    baseline: &'a HashSet<u32>,
    first_seen: &'a HashMap<u32, u32>,
}

#[cfg(any(test, debug_assertions))]
pub(crate) fn note_session_affiliated_pid(pid: u32) {
    AFFILIATED_PIDS.lock_recover().insert(pid);
}

pub(crate) fn is_session_affiliated_pid(pid: u32) -> bool {
    AFFILIATED_PIDS.lock_recover().contains(&pid)
}

pub(crate) fn has_noted_session_affiliated_pids() -> bool {
    !AFFILIATED_PIDS.lock_recover().is_empty()
}

pub(crate) fn session_affiliated_or_agent(pid: u32) -> bool {
    is_session_affiliated_pid(pid)
        || crate::agent_process::unix_process_group_ps::looks_like_malvin_agent(pid)
}

#[cfg(test)]
pub(crate) fn pid_is_session_affiliated(
    pid: u32,
    start_ppid: u32,
    ctx: &AffiliationCtx<'_>,
) -> bool {
    pid_is_session_affiliated_impl(pid, start_ppid, ctx)
}

fn pid_is_session_affiliated_impl(pid: u32, start_ppid: u32, ctx: &AffiliationCtx<'_>) -> bool {
    let malvin_pid = std::process::id();
    if pid == malvin_pid {
        return true;
    }
    let mut current_ppid = start_ppid;
    let mut visited = HashSet::new();
    loop {
        if current_ppid == malvin_pid {
            return true;
        }
        if ctx.agent_pgid.is_some_and(|pg| {
            ctx.rows
                .iter()
                .any(|row| row.pid == current_ppid && row.pgid == pg)
        }) {
            return true;
        }
        if !visited.insert(current_ppid) {
            break;
        }
        if current_ppid <= INIT_PID {
            break;
        }
        if ctx.baseline.contains(&current_ppid) && current_ppid != malvin_pid {
            break;
        }
        current_ppid = ctx
            .first_seen
            .get(&current_ppid)
            .copied()
            .or_else(|| {
                ctx.rows
                    .iter()
                    .find(|row| row.pid == current_ppid)
                    .map(|row| row.ppid)
            })
            .unwrap_or(INIT_PID);
    }
    false
}
