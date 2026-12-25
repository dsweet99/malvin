use std::path::Path;

pub(crate) const OWNER_PID_FILE: &str = "owner.pid";

pub(crate) fn record_run_owner(run_dir: &Path) -> std::io::Result<()> {
    std::fs::write(
        run_dir.join(OWNER_PID_FILE),
        format!("{}\n", std::process::id()),
    )
}

pub(crate) fn run_is_active(run_dir: &Path) -> bool {
    crate::pid_lock::live_holder(&run_dir.join(OWNER_PID_FILE)).is_some()
}

#[cfg(test)]
pub(crate) fn record_exited_owner(run_dir: &Path) {
    std::fs::write(run_dir.join(OWNER_PID_FILE), format!("{}\n", u32::MAX)).expect("owner file");
}
