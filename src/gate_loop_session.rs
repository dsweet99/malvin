use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct GateIterationCell(Arc<AtomicUsize>);

impl GateIterationCell {
    pub fn set(&self, iteration: usize) {
        self.0.store(iteration, Ordering::Relaxed);
    }

    #[must_use]
    pub fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

static QUALITY_GATES_JUST_RAN: Mutex<bool> = Mutex::new(false);
static ROUTER_SESSION_START: Mutex<Option<Instant>> = Mutex::new(None);

fn set_router_session_start(at: Option<Instant>) {
    *ROUTER_SESSION_START
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = at;
}

#[must_use]
pub fn router_session_elapsed() -> Option<Duration> {
    let start = *ROUTER_SESSION_START
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    elapsed_between(start, Instant::now())
}

fn elapsed_between(start: Option<Instant>, now: Instant) -> Option<Duration> {
    start.map(|s| now.saturating_duration_since(s))
}

pub fn set_quality_gates_just_ran(ran: bool) {
    *QUALITY_GATES_JUST_RAN
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = ran;
}

#[must_use]
pub fn quality_gates_just_ran() -> bool {
    *QUALITY_GATES_JUST_RAN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

pub fn reset_for_independent_run() {
    set_quality_gates_just_ran(false);
    set_router_session_start(Some(Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_iteration_cell_clones_share_state_and_quality_gates_just_ran_round_trip() {
        {
            let cell = GateIterationCell::default();
            let watcher_copy = cell.clone();
            assert_eq!(watcher_copy.get(), 0);
            cell.set(3);
            assert_eq!(watcher_copy.get(), 3);
        }
        {
            set_quality_gates_just_ran(true);
            assert!(quality_gates_just_ran());
            set_quality_gates_just_ran(false);
            assert!(!quality_gates_just_ran());
        }
    }

    #[test]
    fn reset_for_independent_run_clears_process_global_gate_flags() {
        set_quality_gates_just_ran(true);
        reset_for_independent_run();
        assert!(!quality_gates_just_ran());
        assert!(router_session_elapsed().is_some_and(|d| d < Duration::from_mins(1)));
    }

    #[test]
    fn elapsed_between_measures_from_recorded_start() {
        let now = Instant::now();
        let start = now.checked_sub(Duration::from_secs(90)).expect("instant");
        assert_eq!(
            elapsed_between(Some(start), now),
            Some(Duration::from_secs(90))
        );
        assert_eq!(elapsed_between(None, now), None);
    }
}
