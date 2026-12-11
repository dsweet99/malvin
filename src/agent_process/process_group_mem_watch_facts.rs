use tracing::warn;

use crate::agent_process::process_group_rss::MemorySample;

#[derive(Clone, Copy)]
pub(super) struct WatchTarget {
    pub(super) pgid: Option<u32>,
    pub(super) limit_bytes: u64,
}

#[cfg(unix)]
pub(super) fn cgroup_oom_kill_facts(
    target: WatchTarget,
) -> Option<crate::agent_process::sandbox_oom::SandboxOomKillFacts<'static>> {
    let cgroup = crate::agent_process::agent_cgroup::active_agent_cgroup_for(target.pgid)?;
    let oom_kills = cgroup.oom_kill_count();
    if oom_kills == 0 {
        return None;
    }
    warn!(
        oom_kills,
        limit_bytes = target.limit_bytes,
        pgid = target.pgid,
        "kernel OOM-killed a process in the malvin agent cgroup; terminating"
    );
    Some(oom_facts(
        target,
        crate::agent_process::sandbox_oom::OOM_REASON_CGROUP_OOM_KILL,
        None,
    ))
}

#[cfg(unix)]
pub(super) fn memory_kill_facts(
    target: WatchTarget,
    sample: Option<MemorySample>,
) -> crate::agent_process::sandbox_oom::SandboxOomKillFacts<'static> {
    let limit_bytes = target.limit_bytes;
    let pgid = target.pgid;
    sample.map_or_else(
        || {
            warn!(
                limit_bytes,
                pgid, "malvin sandbox cannot measure memory; terminating (fail-closed)"
            );
            oom_facts(
                target,
                crate::agent_process::sandbox_oom::OOM_REASON_MEASUREMENT_FAIL_CLOSED,
                None,
            )
        },
        |sample| {
            let metric = sample.metric.label();
            warn!(
                memory_bytes = sample.bytes,
                memory_metric = metric,
                limit_bytes,
                pgid,
                "malvin sandbox {metric} exceeded memory limit; terminating"
            );
            oom_facts(
                target,
                crate::agent_process::sandbox_oom::OOM_REASON_MEMORY_LIMIT,
                Some(sample),
            )
        },
    )
}

#[cfg(unix)]
const fn oom_facts(
    target: WatchTarget,
    reason: &'static str,
    sample: Option<MemorySample>,
) -> crate::agent_process::sandbox_oom::SandboxOomKillFacts<'static> {
    crate::agent_process::sandbox_oom::SandboxOomKillFacts {
        reason,
        memory_bytes: match sample {
            Some(sample) => Some(sample.bytes),
            None => None,
        },
        memory_metric: match sample {
            Some(sample) => Some(sample.metric.label()),
            None => None,
        },
        limit_bytes: target.limit_bytes,
        pgid: match target.pgid {
            Some(pgid) => pgid,
            None => 0,
        },
    }
}
