use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcState {
    Absent,
    Exited,
    Live,
    Unknown,
}

impl ProcState {
    #[must_use]
    pub const fn from_proc_state_char(state: char) -> Self {
        match state {
            'Z' | 'X' | 'x' => Self::Exited,
            _ => Self::Live,
        }
    }

    #[must_use]
    pub const fn has_exited(self) -> bool {
        matches!(self, Self::Absent | Self::Exited)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildHealth {
    pub state: ProcState,
    pub counters_trusted: bool,
    pub cpu_time_total: u64,
    pub thread_count: Option<u32>,
    pub voluntary_ctxt: Option<u64>,
    pub sample_time: Instant,
}

impl ChildHealth {
    pub(crate) fn process_absent() -> Self {
        Self {
            state: ProcState::Absent,
            counters_trusted: true,
            cpu_time_total: 0,
            thread_count: None,
            voluntary_ctxt: None,
            sample_time: Instant::now(),
        }
    }

    pub(crate) fn cannot_sample() -> Self {
        Self {
            state: ProcState::Unknown,
            counters_trusted: false,
            cpu_time_total: 0,
            thread_count: None,
            voluntary_ctxt: None,
            sample_time: Instant::now(),
        }
    }
}
