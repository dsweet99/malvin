use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const THREADS_WAITING_ON_DISK: usize = 16;
const CACHE_TAG_FILE: &str = "CACHEDIR.TAG";
const CACHE_TAG_SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";

fn has_cache_tag_signature(tag_path: &Path) -> bool {
    let mut start = [0; CACHE_TAG_SIGNATURE.len()];
    std::fs::File::open(tag_path)
        .and_then(|mut tag| tag.read_exact(&mut start))
        .is_ok_and(|()| start == CACHE_TAG_SIGNATURE)
}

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

    fn of_dir(work_dir: &Path, rel_dir: &Path, file_names: [&str; N]) -> Self {
        let mut scan = Self::empty();
        let Ok(entries) = std::fs::read_dir(work_dir.join(rel_dir)) else {
            return scan;
        };
        let is_workspace_root = rel_dir.as_os_str().is_empty();
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            if name == CACHE_TAG_FILE
                && !is_workspace_root
                && file_type.is_file()
                && has_cache_tag_signature(&entry.path())
            {
                return Self::empty();
            }
            if file_type.is_dir() {
                if name != ".git" {
                    scan.subdirs.push(rel_dir.join(name));
                }
            } else if file_type.is_file()
                && let Some(slot) = file_names.iter().position(|wanted| name == *wanted)
            {
                scan.found[slot].push(rel_dir.join(name));
            }
        }
        scan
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
            scan.append(DirScan::of_dir(work_dir, rel_dir, file_names));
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
