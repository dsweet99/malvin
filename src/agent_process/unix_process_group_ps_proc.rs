use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

const STAT_PREFIX_BYTES: usize = 256;

pub(crate) struct ProcRow {
    pub pid: u32,
    pub pgid: u32,
    pub ppid: u32,
}

pub(super) fn snapshot_pids_from_proc() -> Option<HashSet<u32>> {
    let mut pids = HashSet::new();
    for entry in std::fs::read_dir("/proc").ok()? {
        let Ok(entry) = entry else {
            continue;
        };
        if let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() {
            pids.insert(pid);
        }
    }
    Some(pids)
}

pub(super) fn list_proc_rows_from_proc() -> Option<Vec<ProcRow>> {
    let mut rows = Vec::new();
    for entry in std::fs::read_dir("/proc").ok()? {
        if let Some(row) = proc_row_from_dir_entry(entry.ok()?) {
            rows.push(row);
        }
    }
    Some(rows)
}

fn read_stat_prefix(path: &Path) -> Option<String> {
    let mut prefix = [0u8; STAT_PREFIX_BYTES];
    let len = std::fs::File::open(path).ok()?.read(&mut prefix).ok()?;
    Some(String::from_utf8_lossy(&prefix[..len]).into_owned())
}

fn proc_row_from_dir_entry(entry: std::fs::DirEntry) -> Option<ProcRow> {
    let pid: u32 = entry.file_name().to_string_lossy().parse().ok()?;
    let stat = read_stat_prefix(&entry.path().join("stat"))?;
    let after_comm = stat.rsplit_once(") ")?.1;
    let mut fields = after_comm.split_whitespace();
    let _state = fields.next()?;
    let parent_pid: u32 = fields.next()?.parse().ok()?;
    let pgrp: u32 = fields.next()?.parse().ok()?;
    Some(ProcRow {
        pid,
        pgid: pgrp,
        ppid: parent_pid,
    })
}
