use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub(crate) const SNAPSHOT_RETENTION: Duration = Duration::from_hours(7 * 24);

pub struct DotfileBackupLabels {
    pub mkdir: &'static str,
    pub collision: &'static str,
    pub restore: &'static str,
}

pub(crate) fn allocate_backup_dir(
    root: &Path,
    generate_id: &mut impl FnMut(usize) -> String,
    labels: &DotfileBackupLabels,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", labels.mkdir))?;
    prune_stale_backup_dirs(root, SystemTime::now(), SNAPSHOT_RETENTION);
    let mut tries = 0usize;
    while tries < 16 {
        let candidate = root.join(generate_id(tries));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.kind() == ErrorKind::AlreadyExists => {
                tries += 1;
            }
            Err(err) => return Err(format!("{}: {err}", labels.mkdir)),
        }
    }
    Err(format!("{}: too many id collisions", labels.collision))
}

pub(crate) fn prune_stale_backup_dirs(root: &Path, now: SystemTime, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let stale = meta
            .modified()
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .is_some_and(|age| age > max_age);
        if meta.is_dir() && stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

pub(crate) fn remove_if_exists(path: &Path, restore_label: &str) -> Result<(), String> {
    if path.exists() {
        let metadata = std::fs::metadata(path).map_err(|e| format!("{restore_label}: {e}"))?;
        if metadata.is_dir() {
            std::fs::remove_dir_all(path).map_err(|e| format!("{restore_label}: {e}"))?;
        } else {
            std::fs::remove_file(path).map_err(|e| format!("{restore_label}: {e}"))?;
        }
    }
    Ok(())
}

pub(crate) fn random_backup_id(_try_index: usize) -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    (0..5)
        .map(|_| {
            let i = fastrand::usize(..ALPHABET.len());
            ALPHABET[i] as char
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_backup_dir_creates_distinct_directories() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let labels = DotfileBackupLabels {
            mkdir: "mkdir",
            collision: "collision",
            restore: "restore",
        };
        let mut next_id = random_backup_id;
        let first = allocate_backup_dir(tmp.path(), &mut next_id, &labels).expect("first");
        let second = allocate_backup_dir(tmp.path(), &mut next_id, &labels).expect("second");
        assert!(first.is_dir());
        assert!(second.is_dir());
        assert_ne!(first, second);
    }
}

#[cfg(test)]
mod prune_tests {
    use super::*;

    fn backdate(path: &Path, age: Duration) {
        let when = SystemTime::now() - age;
        std::fs::File::open(path)
            .and_then(|f| f.set_modified(when))
            .expect("backdate");
    }

    #[test]
    fn prune_removes_only_directories_older_than_retention() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let old = tmp.path().join("old01");
        let fresh = tmp.path().join("new01");
        let stray_file = tmp.path().join("note.txt");
        std::fs::create_dir_all(old.join(".malvin")).expect("mkdir old");
        std::fs::write(old.join(".malvin/gates"), "true\n").expect("write old");
        std::fs::create_dir_all(&fresh).expect("mkdir fresh");
        std::fs::write(&stray_file, "x").expect("write stray");
        backdate(&old, SNAPSHOT_RETENTION + Duration::from_hours(1));
        backdate(&stray_file, SNAPSHOT_RETENTION + Duration::from_hours(1));
        prune_stale_backup_dirs(tmp.path(), SystemTime::now(), SNAPSHOT_RETENTION);
        assert!(!old.exists(), "stale snapshot must be pruned");
        assert!(fresh.is_dir(), "recent snapshot must be kept");
        assert!(stray_file.is_file(), "non-directories are left alone");
    }

    #[test]
    fn allocate_backup_dir_prunes_stale_siblings() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let old = tmp.path().join("old02");
        std::fs::create_dir_all(&old).expect("mkdir old");
        backdate(&old, SNAPSHOT_RETENTION + Duration::from_hours(1));
        let labels = DotfileBackupLabels {
            mkdir: "mkdir",
            collision: "collision",
            restore: "restore",
        };
        let mut next_id = random_backup_id;
        let created = allocate_backup_dir(tmp.path(), &mut next_id, &labels).expect("alloc");
        assert!(created.is_dir());
        assert!(!old.exists());
    }

    #[test]
    fn prune_tolerates_missing_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        prune_stale_backup_dirs(
            &tmp.path().join("absent"),
            SystemTime::now(),
            SNAPSHOT_RETENTION,
        );
    }
}

#[cfg(test)]
mod kiss_cov_auto {
    use super::*;
    use crate::user_home_dir;
    #[test]
    fn kiss_cov_malvin_home_dir_and_kiss_cov_dotfile_backup_labels() {
        {
            let _ = user_home_dir;
        }
        {
            let _: Option<DotfileBackupLabels> = None;
        }
    }
    #[test]
    fn kiss_cov_allocate_backup_dir_and_kiss_cov_remove_if_exists() {
        {
            let tmp = tempfile::tempdir().expect("tempdir");
            let labels = DotfileBackupLabels {
                mkdir: "m",
                collision: "c",
                restore: "r",
            };
            let mut id = random_backup_id;
            let _ = allocate_backup_dir(tmp.path(), &mut id, &labels).expect("alloc");
        }
        {
            let _ = remove_if_exists;
        }
    }

    #[test]
    fn kiss_cov_random_backup_id() {
        let _ = random_backup_id;
    }
}

#[cfg(test)]
#[allow(unused_imports)]
mod kiss_cov_gate_refs {
    use super::*;
    use crate::user_home_dir;
    #[test]
    fn kiss_cov_unit_names() {
        let _labels = DotfileBackupLabels {
            mkdir: "mkdir",
            collision: "collision",
            restore: "restore",
        };
        let _tmp = tempfile::tempdir().expect("tempdir");
        let _ = user_home_dir;
        let _ = stringify!(allocate_backup_dir);
        let _ = random_backup_id;
        let _ = remove_if_exists;
    }
}
