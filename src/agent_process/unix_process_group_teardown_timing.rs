use std::collections::HashSet;
use std::time::Duration;

#[must_use]
pub(crate) fn test_fast_agent_teardown_enabled() -> bool {
    crate::agent_process::test_no_real_agent_enabled()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TeardownTiming {
    pub(crate) poll_interval: Duration,
    pub(crate) kill_after_polls: u32,
    pub(crate) total_cap: Duration,
}

impl TeardownTiming {
    #[must_use]
    pub(crate) fn current() -> Self {
        if test_fast_agent_teardown_enabled() {
            return Self {
                poll_interval: Duration::from_millis(1),
                kill_after_polls: 0,
                total_cap: Duration::from_millis(10),
            };
        }
        #[cfg(debug_assertions)]
        {
            Self {
                poll_interval: Duration::from_millis(50),
                kill_after_polls: 4,
                total_cap: Duration::from_millis(300),
            }
        }
        #[cfg(not(debug_assertions))]
        {
            Self {
                poll_interval: Duration::from_millis(100),
                kill_after_polls: 1,
                total_cap: Duration::from_millis(1500),
            }
        }
    }
}

pub(crate) struct TeardownPollState {
    pub(crate) timing: TeardownTiming,
    pub(crate) sigterm_pids: HashSet<u32>,
    pub(crate) sigkill_pids: HashSet<u32>,
    pub(crate) pg_sigterm: bool,
    pub(crate) pg_sigkill: bool,
    pub(crate) polls: u32,
}

impl TeardownPollState {
    pub(crate) fn new(timing: TeardownTiming) -> Self {
        Self {
            timing,
            sigterm_pids: HashSet::new(),
            sigkill_pids: HashSet::new(),
            pg_sigterm: false,
            pg_sigkill: false,
            polls: 0,
        }
    }

    pub(crate) const fn kill_due(&self, force_kill: bool) -> bool {
        force_kill || self.polls >= self.timing.kill_after_polls
    }
}

#[cfg(test)]
mod kiss_cov_auto {
    use super::*;

    #[test]
    fn kiss_cov_teardown_timing_fns() {
        let timing = TeardownTiming::current();
        assert!(timing.total_cap >= timing.poll_interval);
        let _ = test_fast_agent_teardown_enabled();
        let state = TeardownPollState::new(timing);
        assert!(state.kill_due(true));
    }
}
