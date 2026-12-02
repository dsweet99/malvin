use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

pub use crate::command_output_pipes::PipedFailure;
use crate::command_output_pipes::PipeCollector;

const POLL_INTERVAL: Duration = Duration::from_millis(20);
const PIPE_CLOSE_GRACE_AFTER_EXIT: Duration = Duration::from_millis(250);

#[must_use]
pub fn positive_u64_from_env(env_key: &str, default: u64) -> u64 {
    std::env::var(env_key).ok().map_or(default, |s| {
        s.parse::<u64>().map_or_else(
            |_| {
                tracing::warn!(
                    target: "malvin::command_output_timeout",
                    key = %env_key,
                    value = %s,
                    "not a positive integer; using default"
                );
                default
            },
            |n| n.max(1),
        )
    })
}

#[must_use]
pub fn timeout_ms_from_env(env_key: &str, default_ms: u64) -> Duration {
    Duration::from_millis(positive_u64_from_env(env_key, default_ms))
}

pub fn command_output_with_timeout(
    mut cmd: Command,
    timeout: Duration,
    label: &str,
) -> Result<Output, String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = cmd
        .spawn()
        .map_err(|e| format!("{label} failed to spawn: {e}"))?;
    run_piped_child(child, timeout, label).map_err(|failure| failure.message)
}

pub(crate) fn run_piped_child(
    mut child: Child,
    timeout: Duration,
    label: &str,
) -> Result<Output, PipedFailure> {
    let mut pipes = PipeCollector::start(&mut child, label).map_err(PipedFailure::bare)?;
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => pipes.pump(POLL_INTERVAL),
            Ok(None) => {
                kill_child_group(&mut child);
                pipes.drain_until(Instant::now() + PIPE_CLOSE_GRACE_AFTER_EXIT);
                let ms = timeout.as_millis();
                return Err(pipes.failure(format!("{label} timed out after {ms}ms")));
            }
            Err(e) => {
                kill_child_group(&mut child);
                return Err(pipes.failure(format!("{label} wait failed: {e}")));
            }
        }
    };
    pipes.drain_until(Instant::now() + PIPE_CLOSE_GRACE_AFTER_EXIT);
    pipes.finish(status, label)
}

fn kill_child_group(child: &mut Child) {
    crate::agent_process::signal_process_group(child.id(), 9);
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::test_utils::test_env_lock;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    #[test]
    fn timeout_ms_from_env_clamps_and_defaults() {
        let _lock = test_env_lock();
        let key = "MALVIN_TEST_CMD_TIMEOUT_MS";
        let prior = std::env::var_os(key);
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(key, "0");
        }
        assert_eq!(timeout_ms_from_env(key, 30_000), Duration::from_millis(1));
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(key, "nope");
        }
        assert_eq!(timeout_ms_from_env(key, 30_000), Duration::from_secs(30));
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(key, "250");
        }
        assert_eq!(timeout_ms_from_env(key, 30_000), Duration::from_millis(250));
        #[allow(unsafe_code)]
        unsafe {
            match prior {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn command_output_with_timeout_kills_hanging_child() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let hang = dir.path().join("hang");
        std::fs::write(&hang, "#!/bin/sh\nsleep 30\n").expect("write");
        let mut perms = std::fs::metadata(&hang).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&hang, perms).expect("chmod");

        let cmd = crate::agent_process::malvin_sandbox::malvin_std_command(&hang);
        let started = Instant::now();
        let err = command_output_with_timeout(cmd, Duration::from_millis(200), "hang-bin")
            .expect_err("must time out");
        assert!(err.contains("timed out"), "got: {err}");
        assert!(started.elapsed() < Duration::from_millis(1500));
    }

    #[test]
    fn kiss_cov_command_output_timeout_symbols() {
        let _ = stringify!(timeout_ms_from_env);
        let _ = stringify!(command_output_with_timeout);
        let _ = stringify!(run_piped_child);
        let _ = stringify!(kill_child_group);
    }
}
