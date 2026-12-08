use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

fn unique_tmp_beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    PathBuf::from(tmp_name)
}

pub(crate) fn replace_atomically(path: &Path, text: &str) -> Result<(), String> {
    replace_atomically_bytes(path, text.as_bytes())
}

pub(crate) fn replace_atomically_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = unique_tmp_beside(path);
    let written = std::fs::File::create(&tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .map_err(|e| format!("cannot write {}: {e}", tmp.display()))
        .and_then(|()| {
            std::fs::rename(&tmp, path)
                .map_err(|e| format!("cannot replace {}: {e}", path.display()))
        });
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

pub(crate) fn publish_new_file(
    path: &Path,
    fill: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<bool> {
    let tmp = unique_tmp_beside(path);
    let published = std::fs::File::create(&tmp)
        .and_then(|_| fill(&tmp))
        .and_then(|()| std::fs::hard_link(&tmp, path));
    let _ = std::fs::remove_file(&tmp);
    match published {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

pub(crate) fn publish_pid_file(path: &Path, pid: u32) -> std::io::Result<bool> {
    publish_new_file(path, |tmp| std::fs::write(tmp, format!("{pid}\n")))
}

pub(crate) fn write_json_pretty<T: serde::Serialize + ?Sized>(
    path: &Path,
    value: &T,
) -> Result<(), String> {
    let body = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    replace_atomically(path, &body)
}

#[must_use]
pub(crate) fn read_json_array(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
        .and_then(|value| match value {
            serde_json::Value::Array(items) => Some(items),
            _ => None,
        })
        .unwrap_or_default()
}

pub(crate) fn lock_beside(path: &Path, wait: Duration) -> Result<std::fs::File, String> {
    let mut lock_name = path.as_os_str().to_owned();
    lock_name.push(".lock");
    let lock_path = PathBuf::from(lock_name);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("cannot open {}: {e}", lock_path.display()))?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::WouldBlock) if start.elapsed() < wait => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "{} is locked by another running malvin command",
                    path.display()
                ));
            }
            Err(std::fs::TryLockError::Error(e)) => {
                return Err(format!("cannot lock {}: {e}", lock_path.display()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::replace_atomically;

    #[test]
    fn concurrent_replacements_never_fail_or_leave_a_torn_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("cache.json");
        let bodies: Vec<String> = (0..4).map(|i| format!("{i}").repeat(64 * 1024)).collect();
        std::thread::scope(|scope| {
            for body in &bodies {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..40 {
                        replace_atomically(path, body).expect("replace");
                    }
                });
            }
        });
        let last = std::fs::read_to_string(&path).expect("read");
        assert!(bodies.contains(&last), "torn file of {} bytes", last.len());
        let leftovers = std::fs::read_dir(dir.path()).expect("dir").count();
        assert_eq!(leftovers, 1, "temporary files must not be left behind");
    }

    #[test]
    fn published_pid_file_is_never_visible_empty_and_has_one_winner() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("holder.lock");
        let won = super::publish_new_file(&path, |tmp| {
            assert!(!path.exists(), "lock must not be visible before it holds a pid");
            assert!(super::publish_pid_file(&path, 4242).expect("contender"));
            std::fs::write(tmp, "1\n")
        })
        .expect("publish");
        assert!(!won, "a second publisher must lose once the path exists");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "4242\n");
        let failed = super::publish_new_file(&dir.path().join("x.lock"), |_| {
            Err(std::io::Error::other("fill failed"))
        });
        assert!(failed.is_err());
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .expect("dir")
            .map(|e| e.expect("entry").file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("holder.lock")]);
    }

    #[test]
    fn json_round_trip_creates_parent_and_tolerates_missing_or_non_array() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("nested").join("items.json");
        assert!(super::read_json_array(&path).is_empty());
        super::write_json_pretty(&path, &serde_json::json!([{"id": "a"}])).expect("write");
        assert_eq!(
            super::read_json_array(&path),
            vec![serde_json::json!({"id": "a"})]
        );
        super::write_json_pretty(&path, &serde_json::json!({"id": "a"})).expect("write");
        assert!(super::read_json_array(&path).is_empty());
    }
}
