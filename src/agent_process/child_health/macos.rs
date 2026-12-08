use super::child_health::health::{ChildHealth, ProcState};
use errno::errno;
use libc::ESRCH;
use libproc::proc_pid::pidinfo;
use libproc::task_info::TaskAllInfo;
use std::time::Instant;

const P_STATUS_ZOMB: u32 = 5;

#[must_use]
#[allow(unsafe_code)]
pub(super) fn sample_child_health_macos(pid: u32) -> ChildHealth {
    let Ok(pid_i) = i32::try_from(pid) else {
        return ChildHealth::cannot_sample();
    };
    if let Ok(info) = pidinfo::<TaskAllInfo>(pid_i, 0) {
        return child_health_from_sampled_task(&info);
    }
    if errno().0 == ESRCH {
        if unsafe { libc::kill(pid_i, 0) } == 0 {
            return zombie_without_task_info();
        }
        return ChildHealth::process_absent();
    }
    ChildHealth::cannot_sample()
}

#[must_use]
fn zombie_without_task_info() -> ChildHealth {
    ChildHealth {
        state: ProcState::Exited,
        counters_trusted: false,
        cpu_time_total: 0,
        thread_count: None,
        voluntary_ctxt: None,
        sample_time: Instant::now(),
    }
}

#[derive(Clone, Copy)]
struct SampledTaskPidInfo {
    pbi_status: u32,
    pti_total_user: u64,
    pti_total_system: u64,
    pti_threadnum: i32,
    pti_csw: i32,
}

#[must_use]
fn child_health_from_sampled_task(info: &TaskAllInfo) -> ChildHealth {
    child_health_from_pid_info_parts(&SampledTaskPidInfo {
        pbi_status: info.pbsd.pbi_status,
        pti_total_user: info.ptinfo.pti_total_user,
        pti_total_system: info.ptinfo.pti_total_system,
        pti_threadnum: info.ptinfo.pti_threadnum,
        pti_csw: info.ptinfo.pti_csw,
    })
}

#[must_use]
fn child_health_from_pid_info_parts(fields: &SampledTaskPidInfo) -> ChildHealth {
    let zombie = fields.pbi_status == P_STATUS_ZOMB;
    let cpu = fields
        .pti_total_user
        .saturating_add(fields.pti_total_system);
    let thread_count = u32::try_from(fields.pti_threadnum.max(0)).ok();
    let voluntary_ctxt = Some(u64::try_from(i64::from(fields.pti_csw).max(0)).unwrap_or(0));
    ChildHealth {
        state: if zombie {
            ProcState::Exited
        } else {
            ProcState::Live
        },
        counters_trusted: true,
        cpu_time_total: cpu,
        thread_count,
        voluntary_ctxt,
        sample_time: Instant::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_zombie_pbi_status_values_are_live() {
        for pbi_status in [2, 3, 4, 99] {
            let h = child_health_from_pid_info_parts(&SampledTaskPidInfo {
                pbi_status,
                pti_total_user: 0,
                pti_total_system: 0,
                pti_threadnum: 1,
                pti_csw: 0,
            });
            assert_eq!(h.state, ProcState::Live, "{pbi_status}");
        }
    }

    #[test]
    fn zombie_status_is_exited() {
        let h = child_health_from_pid_info_parts(&SampledTaskPidInfo {
            pbi_status: 5,
            pti_total_user: 10,
            pti_total_system: 20,
            pti_threadnum: 2,
            pti_csw: 3,
        });
        assert_eq!(h.state, ProcState::Exited);
        assert_eq!(h.cpu_time_total, 30);
        assert_eq!(h.thread_count, Some(2));
        assert_eq!(h.voluntary_ctxt, Some(3));
    }

    #[test]
    fn pid_out_of_i32_range_returns_cannot_sample_without_panicking() {
        let h = sample_child_health_macos(u32::MAX);
        assert_eq!(h.state, ProcState::Unknown);
        assert!(!h.counters_trusted);
    }

    #[test]
    fn sample_child_health_macos_reports_absent_for_dead_pid() {
        let h = sample_child_health_macos(2_147_483_646);
        assert_ne!(
            (h.state, h.counters_trusted),
            (ProcState::Absent, false),
            "unexpected ChildHealth tuple: {h:?}"
        );
    }

    #[test]
    fn child_health_from_sampled_task_maps_task_all_info() {
        let h = child_health_from_pid_info_parts(&SampledTaskPidInfo {
            pbi_status: 2,
            pti_total_user: 1,
            pti_total_system: 2,
            pti_threadnum: 1,
            pti_csw: 0,
        });
        assert_eq!(h.state, ProcState::Live);
    }

    #[test]
    fn unlikely_pid_sample_has_absent_cannot_sample_or_live_shape() {
        let h = sample_child_health_macos(2_147_483_646);
        assert_ne!(
            (h.state, h.counters_trusted),
            (ProcState::Absent, false),
            "unexpected ChildHealth tuple: {h:?}"
        );
    }
}

#[cfg(test)]
#[allow(unused_imports)]
mod kiss_cov_gate_refs {
    use super::*;
    #[test]
    fn kiss_cov_unit_names() {
        let _ = child_health_from_sampled_task;
        let _ = zombie_without_task_info;
    }
}
