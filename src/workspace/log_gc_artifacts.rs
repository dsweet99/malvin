use std::io::Read;
use std::path::Path;

const RUN_SCRATCH_DIR: &str = "_run";
const MIN_ARTIFACT_BYTES: u64 = 64 * 1024;
pub(crate) const ARTIFACT_MIN_AGE_DAYS: i64 = 7;
const ARTIFACT_MAGICS: [&[u8]; 3] = [b"\x7fELF", b"!<arch>\n", b"rust\0\0\0"];
const WHEEL_EXTENSION: &str = "whl";

fn has_artifact_magic(path: &Path) -> bool {
    let mut head = [0u8; 8];
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(n) = file.read(&mut head) else {
        return false;
    };
    ARTIFACT_MAGICS
        .iter()
        .any(|magic| head[..n].starts_with(magic))
}

pub(crate) fn is_build_artifact(path: &Path, len: u64) -> bool {
    if len < MIN_ARTIFACT_BYTES {
        return false;
    }
    let is_wheel = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(WHEEL_EXTENSION));
    is_wheel || has_artifact_magic(path)
}

fn trim_dir(dir: &Path, freed: &mut u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            trim_dir(&path, freed);
        } else if meta.is_file()
            && is_build_artifact(&path, meta.len())
            && std::fs::remove_file(&path).is_ok()
        {
            *freed = freed.saturating_add(meta.len());
        }
    }
}

pub(crate) fn trim_build_artifacts(run_dir: &Path) -> u64 {
    let mut freed = 0u64;
    trim_dir(&run_dir.join(RUN_SCRATCH_DIR), &mut freed);
    freed
}

#[cfg(test)]
#[path = "log_gc_artifacts_tests.rs"]
mod log_gc_artifacts_tests;
