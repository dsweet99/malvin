#[cfg(unix)]
use super::unix_process_group_ps::{ProcRow, list_proc_rows};
#[cfg(unix)]
use std::collections::{HashMap, HashSet};

#[cfg(unix)]
pub(crate) fn is_ancestor_pid(ancestor: u32, pid: u32) -> bool {
    if ancestor == pid {
        return true;
    }
    let Some(rows) = list_proc_rows() else {
        return false;
    };
    is_ancestor_pid_from_rows(&rows, ancestor, pid)
}

#[cfg(unix)]
pub(crate) fn is_ancestor_pid_from_rows(rows: &[ProcRow], ancestor: u32, pid: u32) -> bool {
    self_and_ancestor_pids(rows, pid).contains(&ancestor)
}

#[cfg(unix)]
pub(crate) fn self_and_ancestor_pids(rows: &[ProcRow], pid: u32) -> HashSet<u32> {
    let parent_of_pid: HashMap<u32, u32> = rows.iter().map(|row| (row.pid, row.ppid)).collect();
    let mut lineage = HashSet::from([pid]);
    let mut current = pid;
    while let Some(&parent) = parent_of_pid.get(&current) {
        if parent == 0 || !lineage.insert(parent) {
            break;
        }
        current = parent;
    }
    lineage
}
