#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::sync_recover::MutexExt;

use crate::config::malvin_config_file::MalvinConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    modified: Option<std::time::SystemTime>,
    len: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    ctime_ns: i128,
}

fn stamp(path: &Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some(FileStamp {
        modified: meta.modified().ok(),
        len: meta.len(),
        #[cfg(unix)]
        inode: meta.ino(),
        #[cfg(unix)]
        ctime_ns: i128::from(meta.ctime()) * 1_000_000_000 + i128::from(meta.ctime_nsec()),
    })
}

type Entry = (PathBuf, Option<FileStamp>, MalvinConfig);

static SNAPSHOT: Mutex<Option<Entry>> = Mutex::new(None);

pub(crate) fn cached(path: &Path, load: impl FnOnce() -> MalvinConfig) -> MalvinConfig {
    let current = stamp(path);
    if let Some((p, s, cfg)) = SNAPSHOT.lock_recover().as_ref()
        && p == path
        && *s == current
    {
        return cfg.clone();
    }
    let cfg = load();
    *SNAPSHOT.lock_recover() = Some((path.to_path_buf(), current, cfg.clone()));
    cfg
}

#[cfg(test)]
mod tests {
    use super::cached;
    use std::cell::Cell;

    #[test]
    fn rereads_only_when_the_file_changes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "theme = \"light\"\n").expect("write");
        let loads = Cell::new(0);
        let load = || {
            loads.set(loads.get() + 1);
            crate::config::malvin_config_file::parse_malvin_config(
                &std::fs::read_to_string(&path).unwrap(),
            )
        };
        let first = cached(&path, load);
        let second = cached(&path, load);
        assert_eq!(first, second);
        assert_eq!(loads.get(), 1, "unchanged file is not parsed again");
        std::fs::write(&path, "theme = \"dark\"\n").expect("rewrite");
        let third = cached(&path, load);
        assert_eq!(loads.get(), 2, "changed file is parsed again");
        assert_ne!(first.theme, third.theme);
    }
}
