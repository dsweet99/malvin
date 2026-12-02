use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use super::dm_stderr::{append_hook_log, first_line_detail};

#[cfg(not(test))]
static DM_INDEX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(test)]
thread_local! {
    static TEST_INDEX: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn next_dm_index() -> u64 {
    #[cfg(test)]
    {
        TEST_INDEX.with(|index| {
            let next = index.get() + 1;
            index.set(next);
            next
        })
    }
    #[cfg(not(test))]
    {
        DM_INDEX.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
    }
}

#[cfg(test)]
pub(super) fn reset_dm_index_for_test() {
    TEST_INDEX.with(|index| index.set(0));
}

pub(super) fn run_shell_command(
    script: &str,
    params: &[&str],
    stdin_body: Option<&str>,
    timeout: Duration,
) {
    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(script)
        .arg("malvin-dm")
        .args(params)
        .stdin(if stdin_body.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_hook_env(&mut cmd, next_dm_index());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    match cmd.spawn() {
        Ok(child) => finish(child, stdin_body.map(str::to_string), timeout),
        Err(err) => super::print_log_warning(&format!("dm.on_emit failed to start: {err}")),
    }
}

fn apply_hook_env(cmd: &mut Command, index: u64) {
    let work = std::env::current_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let run = crate::workspace::run_id::active_run_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    cmd.env("MALVIN_DM_INDEX", index.to_string())
        .env("MALVIN_RUN_DIR", run)
        .env("MALVIN_WORKSPACE", work);
}

fn finish(mut child: Child, stdin_body: Option<String>, timeout: Duration) {
    if let Some(mut pipe) = child.stdin.take() {
        std::thread::spawn(move || {
            let _ = pipe.write_all(stdin_body.unwrap_or_default().as_bytes());
        });
    }
    match crate::command_output_timeout::run_piped_child(child, timeout, "dm.on_emit") {
        Ok(output) => {
            let summary = format!("dm.on_emit exited {}", output.status);
            append_hook_log(&summary, &output.stdout, &output.stderr);
            if !output.status.success() {
                let detail = first_line_detail(&output.stderr);
                super::print_log_warning(&format!("{summary}{detail}"));
            }
        }
        Err(failure) => {
            append_hook_log(&failure.message, &failure.stdout, &failure.stderr);
            super::print_log_warning(&failure.message);
        }
    }
}
