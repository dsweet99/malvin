use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tracing::warn;

use crate::agent_process::process_group_rss::MemorySample;

pub type MemorySampler = fn(Option<u32>, &HashSet<u32>) -> Option<MemorySample>;

const POLL_INTERVAL: Duration = if cfg!(test) {
    Duration::from_millis(10)
} else {
    Duration::from_millis(500)
};
pub(crate) const MAX_CONSECUTIVE_RSS_SAMPLE_FAILURES: u32 = 3;

pub struct MemWatchHandles {
    pub reader_dead: Arc<std::sync::atomic::AtomicBool>,
    pub pgid: Option<u32>,
    pub limit_bytes: u64,
    pub spawn_pid_baseline: HashSet<u32>,
    pub run_dir: Option<std::path::PathBuf>,
    pub gate_iteration: crate::gate_loop_session::GateIterationCell,
}

#[cfg(unix)]
impl MemWatchHandles {
    const fn target(&self) -> WatchTarget {
        WatchTarget {
            pgid: self.pgid,
            limit_bytes: self.limit_bytes,
        }
    }
}

#[cfg(unix)]
pub async fn watch_process_group_memory(handles: MemWatchHandles) {
    watch_process_group_memory_with_rss_sampler(handles, |pgid, baseline| {
        crate::agent_process::malvin_sandbox::malvin_session_memory_sample(pgid, baseline)
    })
    .await;
}

#[cfg(unix)]
pub async fn watch_process_group_memory_with_rss_sampler(
    handles: MemWatchHandles,
    sample_memory: MemorySampler,
) {
    watch_session_memory_with_rss_sampler(handles, sample_memory).await;
}

#[cfg(unix)]
enum WatchTick {
    Exit,
    Continue,
    Kill(crate::agent_process::sandbox_oom::SandboxOomKillFacts<'static>),
}

#[cfg(unix)]
fn watch_tick(
    handles: &MemWatchHandles,
    sample_memory: MemorySampler,
    consecutive_sample_failures: &mut u32,
) -> WatchTick {
    if let Some(facts) = cgroup_oom_kill_facts(handles.target()) {
        return WatchTick::Kill(facts);
    }
    if !crate::agent_process::malvin_sandbox::sandbox_still_alive(
        handles.pgid,
        &handles.spawn_pid_baseline,
    ) {
        return WatchTick::Exit;
    }
    if kernel_enforces_memory_limit(handles) {
        *consecutive_sample_failures = 0;
        return WatchTick::Continue;
    }
    let sample = sample_memory(handles.pgid, &handles.spawn_pid_baseline);
    let allow_fail_closed = !handles
        .reader_dead
        .load(std::sync::atomic::Ordering::SeqCst);
    if memory_watch_should_terminate(
        sample.map(|sample| sample.bytes),
        handles.limit_bytes,
        consecutive_sample_failures,
        allow_fail_closed,
    ) {
        return WatchTick::Kill(memory_kill_facts(handles.target(), sample));
    }
    WatchTick::Continue
}

#[cfg(unix)]
async fn watch_session_memory_with_rss_sampler(
    handles: MemWatchHandles,
    sample_memory: MemorySampler,
) {
    let handles = Arc::new(handles);
    let mut failures = 0u32;
    loop {
        let shared = Arc::clone(&handles);
        let tick = tokio::task::spawn_blocking(move || {
            let tick = watch_tick(&shared, sample_memory, &mut failures);
            (tick, failures)
        })
        .await;
        match tick {
            Ok((WatchTick::Continue, now)) => failures = now,
            Ok((WatchTick::Kill(facts), _)) => {
                terminate_for_memory(&handles, facts).await;
                return;
            }
            Ok((WatchTick::Exit, _)) | Err(_) => return,
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

#[cfg(unix)]
fn kernel_enforces_memory_limit(handles: &MemWatchHandles) -> bool {
    crate::agent_process::agent_cgroup::active_agent_cgroup_for(handles.pgid).is_some()
}

#[cfg(unix)]
async fn terminate_for_memory(
    handles: &MemWatchHandles,
    facts: crate::agent_process::sandbox_oom::SandboxOomKillFacts<'_>,
) {
    record_sandbox_oom_marker(
        handles.run_dir.as_deref(),
        handles.gate_iteration.get(),
        facts,
    );
    crate::agent_process::unix_process_group_teardown::terminate_agent_process_group(
        handles.pgid,
        &handles.spawn_pid_baseline,
    )
    .await;
}

#[cfg(unix)]
fn record_sandbox_oom_marker(
    run_dir: Option<&Path>,
    gate_iteration: usize,
    facts: crate::agent_process::sandbox_oom::SandboxOomKillFacts<'_>,
) {
    let Some(run_dir) = run_dir else {
        return;
    };
    let record =
        crate::agent_process::sandbox_oom::SandboxOomKillRecord::from_facts(gate_iteration, facts);
    if let Err(e) = crate::agent_process::sandbox_oom::record_sandbox_oom_kill(run_dir, record) {
        warn!(error = %e, "failed to write sandbox OOM marker");
    }
}

#[cfg(unix)]
#[allow(clippy::missing_const_for_fn)]
pub(crate) fn memory_watch_should_terminate(
    rss: Option<u64>,
    limit_bytes: u64,
    consecutive_failures: &mut u32,
    allow_fail_closed: bool,
) -> bool {
    if let Some(bytes) = rss {
        *consecutive_failures = 0;
        bytes > limit_bytes
    } else if allow_fail_closed {
        *consecutive_failures = consecutive_failures.saturating_add(1);
        *consecutive_failures >= MAX_CONSECUTIVE_RSS_SAMPLE_FAILURES
    } else {
        *consecutive_failures = 0;
        false
    }
}

#[path = "process_group_mem_watch_facts.rs"]
mod facts;
#[cfg(unix)]
use facts::{WatchTarget, cgroup_oom_kill_facts, memory_kill_facts};

#[cfg(test)]
#[path = "process_group_mem_watch_tests.rs"]
mod process_group_mem_watch_tests;

#[cfg(test)]
#[path = "process_group_mem_watch_oom_marker_tests.rs"]
mod process_group_mem_watch_oom_marker_tests;

#[cfg(all(test, unix))]
#[path = "process_group_mem_watch_cgroup_tests.rs"]
mod process_group_mem_watch_cgroup_tests;
