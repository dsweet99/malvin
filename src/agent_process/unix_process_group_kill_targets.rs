use std::collections::{HashMap, HashSet};

pub(crate) use super::session_spawn_affiliation;
#[cfg(test)]
#[path = "session_spawn_affiliation_tests.rs"]
mod session_spawn_affiliation_tests;
use super::unix_process_ancestor::self_and_ancestor_pids;
use super::unix_process_group_ps::{
    INIT_PID, ProcRow, host_protected_pids, is_safe_kill_target, list_proc_rows,
    process_group_member_pids, read_proc_cmdline,
};
#[cfg(any(test, debug_assertions))]
pub(crate) use session_spawn_affiliation::refresh_session_spawn_affiliation;
#[cfg(any(test, debug_assertions))]
pub(crate) use session_spawn_affiliation::note_session_affiliated_pid;
pub(crate) use session_spawn_affiliation::{
    clear_session_spawn_affiliation, has_noted_session_affiliated_pids, is_session_affiliated_pid,
    refresh_session_spawn_affiliation_from, session_affiliated_or_agent,
};

pub(crate) fn descendant_pids(roots: &HashSet<u32>, rows: &[ProcRow]) -> HashSet<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for row in rows {
        children.entry(row.ppid).or_default().push(row.pid);
    }
    let mut seen = HashSet::new();
    let mut queue: Vec<u32> = roots.iter().copied().collect();
    while let Some(pid) = queue.pop() {
        if !seen.insert(pid) {
            continue;
        }
        if let Some(kids) = children.get(&pid) {
            queue.extend(kids);
        }
    }
    seen
}

pub(crate) fn malvin_worker_subtree_pids(rows: &[ProcRow]) -> HashSet<u32> {
    let malvin_pid = std::process::id();
    let workers: HashSet<u32> = descendant_pids(&HashSet::from([malvin_pid]), rows)
        .into_iter()
        .filter(|&pid| {
            pid != malvin_pid
                && read_proc_cmdline(pid)
                    .is_some_and(|cmdline| crate::self_worker::is_worker_cmdline(&cmdline))
        })
        .collect();
    descendant_pids(&workers, rows)
}

pub(crate) fn reparented_init_orphans(baseline: &HashSet<u32>, rows: &[ProcRow]) -> HashSet<u32> {
    let protected = host_protected_pids(rows);
    rows.iter()
        .filter(|row| {
            !baseline.contains(&row.pid)
                && is_safe_kill_target(row.pid, &protected)
                && row.ppid == INIT_PID
                && session_affiliated_or_agent(row.pid)
        })
        .map(|row| row.pid)
        .collect()
}

pub(crate) fn affiliated_session_pids(baseline: &HashSet<u32>, rows: &[ProcRow]) -> HashSet<u32> {
    let protected = host_protected_pids(rows);
    rows.iter()
        .filter(|row| {
            !baseline.contains(&row.pid)
                && is_safe_kill_target(row.pid, &protected)
                && is_session_affiliated_pid(row.pid)
        })
        .map(|row| row.pid)
        .collect()
}

pub(crate) fn baseline_amnestied_agent_orphans(
    baseline: &HashSet<u32>,
    rows: &[ProcRow],
) -> HashSet<u32> {
    let protected = host_protected_pids(rows);
    rows.iter()
        .filter(|row| {
            baseline.contains(&row.pid)
                && row.ppid == INIT_PID
                && is_safe_kill_target(row.pid, &protected)
                && is_session_affiliated_pid(row.pid)
        })
        .map(|row| row.pid)
        .collect()
}

pub(crate) fn malvin_session_spawn_pids(baseline: &HashSet<u32>, rows: &[ProcRow]) -> HashSet<u32> {
    let malvin_pid = std::process::id();
    let my_pgid = rows
        .iter()
        .find(|row| row.pid == malvin_pid)
        .map_or(malvin_pid, |row| row.pgid);
    descendant_pids(&HashSet::from([malvin_pid]), rows)
        .into_iter()
        .filter(|pid| {
            if *pid == malvin_pid || *pid <= INIT_PID || baseline.contains(pid) {
                return false;
            }
            rows.iter()
                .find(|row| row.pid == *pid)
                .is_some_and(|row| row.pgid == my_pgid)
                && session_affiliated_or_agent(*pid)
        })
        .collect()
}

fn extend_baseline_teardown_targets(
    targets: &mut HashSet<u32>,
    baseline: &HashSet<u32>,
    rows: &[ProcRow],
) {
    targets.extend(reparented_init_orphans(baseline, rows));
    targets.extend(affiliated_session_pids(baseline, rows));
    targets.extend(baseline_amnestied_agent_orphans(baseline, rows));
    targets.extend(malvin_session_spawn_pids(baseline, rows));
}

fn agent_session_member_pids(pgid: u32, rows: &[ProcRow]) -> HashSet<u32> {
    let pg_members = process_group_member_pids(pgid, rows);
    let mut members = descendant_pids(&pg_members, rows);
    members.extend(&pg_members);
    members.extend(super::agent_cgroup::active_agent_cgroup_member_pids(Some(
        pgid,
    )));
    members
}

pub(crate) fn kill_targets_for_teardown(
    process_group_id: Option<u32>,
    spawn_baseline: Option<&HashSet<u32>>,
) -> HashSet<u32> {
    snapshot_teardown_targets(process_group_id, spawn_baseline).1
}

fn snapshot_teardown_targets(
    process_group_id: Option<u32>,
    spawn_baseline: Option<&HashSet<u32>>,
) -> (Vec<ProcRow>, HashSet<u32>) {
    let rows = list_proc_rows().unwrap_or_default();
    if let Some(baseline) = spawn_baseline.filter(|b| !b.is_empty()) {
        refresh_session_spawn_affiliation_from(&rows, process_group_id, baseline);
    }
    let targets = kill_targets_among(&rows, process_group_id, spawn_baseline);
    (rows, targets)
}

pub(crate) fn signal_targets_for_teardown(
    process_group_id: Option<u32>,
    spawn_baseline: Option<&HashSet<u32>>,
) -> Option<HashSet<u32>> {
    let (rows, targets) = snapshot_teardown_targets(process_group_id, spawn_baseline);
    vetted_signal_targets(targets, &rows, std::process::id())
}

pub(crate) fn vetted_signal_targets(
    targets: HashSet<u32>,
    rows: &[ProcRow],
    malvin_pid: u32,
) -> Option<HashSet<u32>> {
    let lineage = self_and_ancestor_pids(rows, malvin_pid);
    if targets.is_disjoint(&lineage) {
        return Some(targets);
    }
    tracing::warn!(
        target_count = targets.len(),
        "refusing to signal teardown targets: they include malvin or one of its parent processes"
    );
    None
}

pub(crate) fn kill_targets_among(
    rows: &[ProcRow],
    process_group_id: Option<u32>,
    spawn_baseline: Option<&HashSet<u32>>,
) -> HashSet<u32> {
    let mut targets = HashSet::new();
    if let Some(pgid) = process_group_id {
        targets.extend(agent_session_member_pids(pgid, rows));
    }
    if let Some(baseline) = spawn_baseline.filter(|b| !b.is_empty()) {
        extend_baseline_teardown_targets(&mut targets, baseline, rows);
    } else if process_group_id.is_none() {
        targets.extend(affiliated_session_pids(&HashSet::new(), rows));
    }
    if let Some(pid) = crate::local_llm::local_llm_manager_pid() {
        targets.remove(&pid);
    }
    for pid in malvin_worker_subtree_pids(rows) {
        targets.remove(&pid);
    }
    targets
}
