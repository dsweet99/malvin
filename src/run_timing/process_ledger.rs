use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(crate) use super::state::Ledger;
use super::state::RunTiming;

static START: OnceLock<Instant> = OnceLock::new();
static ARMED: AtomicBool = AtomicBool::new(false);

pub fn note_process_start() {
    let _ = START.get_or_init(Instant::now);
}

pub fn arm_process_footnotes() {
    note_process_start();
    ARMED.store(true, Ordering::Relaxed);
}

pub fn emit_process_footnotes_if_armed() {
    if !ARMED.swap(false, Ordering::Relaxed) {
        return;
    }
    if !crate::output::stdout_shows(crate::output::OutputKind::Footnote) {
        return;
    }
    note_process_start();
    let totals = totals_slot()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let wall = START.get().map_or(0, |start| ms(start.elapsed()));
    crate::output::print_as_footnotes(|| {
        super::report::print_timing_and_cost_summary(&footnotes_value(&totals, wall));
    });
}

fn totals_slot() -> &'static Mutex<Ledger> {
    static TOTALS: OnceLock<Mutex<Ledger>> = OnceLock::new();
    TOTALS.get_or_init(|| Mutex::new(Ledger::default()))
}

pub(crate) fn snapshot(timing: &RunTiming) -> Ledger {
    Ledger {
        counters: timing.counters.clone(),
        cost: super::cost::cost_breakdown(timing),
    }
}

pub(crate) fn sync_cursor(timing: &mut RunTiming) {
    timing.ledger_cursor = snapshot(timing);
}

pub(crate) fn contribute(timing: &mut RunTiming) {
    let mut totals = totals_slot()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    absorb(timing, &mut totals);
}

pub(crate) fn absorb(timing: &mut RunTiming, totals: &mut Ledger) {
    let now = snapshot(timing);
    totals.add_delta(&now, &timing.ledger_cursor);
    timing.ledger_cursor = now;
}

fn footnotes_value(totals: &Ledger, wall_ms: u64) -> serde_json::Value {
    let c = &totals.counters;
    let mut value = serde_json::json!({
        "wall_clock_ms": wall_ms,
        "llm_wait_ms": ms(c.llm_wait),
        "tool_calls_ms": ms(c.tool_walls.total()),
        "tool_calls_by_type_ms": c.tool_walls.to_ms_json(),
        "tokens": {
            "steps": c.steps,
            "tokens_in": opt_u64(c.tokens_in),
            "tokens_out": opt_u64(c.tokens_out),
            "cache_read": opt_u64(c.cache_read),
            "cache_write": opt_u64(c.cache_write),
            "reasoning": opt_u64(c.reasoning),
        }
    });
    if let Some(cost) = totals.cost
        && let Some(map) = value.as_object_mut()
    {
        map.insert("cost".into(), cost.to_json());
    }
    value
}

fn opt_u64(value: Option<u64>) -> serde_json::Value {
    value.map_or(serde_json::Value::Null, serde_json::Value::from)
}

fn ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "process_ledger_tests.rs"]
mod process_ledger_tests;
