use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const THREADS_WAITING_ON_DISK: usize = 16;

struct DirScan<const N: usize> {
    subdirs: Vec<PathBuf>,
    found: [Vec<PathBuf>; N],
}

impl<const N: usize> DirScan<N> {
    fn empty() -> Self {
        Self {
            subdirs: Vec::new(),
            found: std::array::from_fn(|_| Vec::new()),
        }
    }

    fn read_dir(&mut self, work_dir: &Path, rel_dir: &Path, file_names: [&str; N]) {
        let Ok(entries) = std::fs::read_dir(work_dir.join(rel_dir)) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            if file_type.is_dir() {
                if name != ".git" {
                    self.subdirs.push(rel_dir.join(name));
                }
            } else if file_type.is_file()
                && let Some(slot) = file_names.iter().position(|wanted| name == *wanted)
            {
                self.found[slot].push(rel_dir.join(name));
            }
        }
    }

    fn append(&mut self, mut other: Self) {
        self.subdirs.append(&mut other.subdirs);
        for (mine, theirs) in self.found.iter_mut().zip(&mut other.found) {
            mine.append(theirs);
        }
    }
}

fn scan_level<const N: usize>(
    work_dir: &Path,
    rel_dirs: &[PathBuf],
    file_names: [&str; N],
) -> DirScan<N> {
    let next = AtomicUsize::new(0);
    let scan_until_drained = || {
        let mut scan = DirScan::empty();
        while let Some(rel_dir) = rel_dirs.get(next.fetch_add(1, Ordering::Relaxed)) {
            scan.read_dir(work_dir, rel_dir, file_names);
        }
        scan
    };
    std::thread::scope(|scope| {
        let helpers: Vec<_> = (1..THREADS_WAITING_ON_DISK.min(rel_dirs.len()))
            .map_while(|_| {
                std::thread::Builder::new()
                    .spawn_scoped(scope, scan_until_drained)
                    .ok()
            })
            .collect();
        let mut level = scan_until_drained();
        for helper in helpers {
            level.append(helper.join().expect("directory scan thread panicked"));
        }
        level
    })
}

#[must_use]
pub(super) fn collect_named_file_relpaths<const N: usize>(
    work_dir: &Path,
    file_names: [&str; N],
) -> [Vec<PathBuf>; N] {
    if crate::git_worktree_toplevel(work_dir).is_none() {
        return file_names.map(|name| root_file_only(work_dir, name));
    }
    let mut walk = DirScan::empty();
    walk.subdirs.push(PathBuf::new());
    while !walk.subdirs.is_empty() {
        let level = std::mem::take(&mut walk.subdirs);
        walk.append(scan_level(work_dir, &level, file_names));
    }
    for rels in &mut walk.found {
        rels.sort();
    }
    walk.found
}

fn root_file_only(work_dir: &Path, file_name: &str) -> Vec<PathBuf> {
    if work_dir.join(file_name).is_file() {
        vec![PathBuf::from(file_name)]
    } else {
        vec![]
    }
}

#[cfg(test)]
#[path = "named_file_walk_tests.rs"]
mod named_file_walk_tests;
