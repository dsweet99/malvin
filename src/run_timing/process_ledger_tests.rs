use std::time::Duration;

use super::{Ledger, absorb, sync_cursor};
use crate::config::malvin_config_file::TokenCostRates;
use crate::run_timing::report::format_timing_stdout_line_from_json;
use crate::run_timing::report_cost_line::format_cost_stdout_line_from_json;
use crate::run_timing::state::RunCounters;
use crate::run_timing::{RunTiming, ToolKind};

fn timing_with(counters: RunCounters) -> RunTiming {
    RunTiming {
        counters,
        ..RunTiming::default()
    }
}

fn absorb_sums_new_work_without_recounting_carried_totals() {
    let mut totals = Ledger::default();
    let mut first = timing_with(RunCounters {
        tokens_in: Some(10),
        llm_wait: Duration::from_millis(100),
        ..RunCounters::default()
    });
    first.add_tool_call_wall(ToolKind::Read, Duration::from_millis(5));
    absorb(&mut first, &mut totals);

    let mut second = first.clone();
    sync_cursor(&mut second);
    second.counters.tokens_in = Some(15);
    second.counters.llm_wait += Duration::from_millis(40);
    second.add_tool_call_wall(ToolKind::Edit, Duration::from_millis(7));
    absorb(&mut second, &mut totals);

    let c = &totals.counters;
    assert_eq!(c.tokens_in, Some(15));
    assert_eq!(c.llm_wait, Duration::from_millis(140));
    assert_eq!(c.tool_walls.total(), Duration::from_millis(12));
    assert_eq!(c.tool_walls.get(ToolKind::Read), Duration::from_millis(5));
    assert_eq!(c.tool_walls.get(ToolKind::Edit), Duration::from_millis(7));
}

fn second_absorb_on_the_same_timer_adds_only_the_increment() {
    let mut totals = Ledger::default();
    let mut timing = timing_with(RunCounters {
        tokens_out: Some(3),
        llm_wait: Duration::from_millis(10),
        ..RunCounters::default()
    });
    absorb(&mut timing, &mut totals);
    timing.counters.tokens_out = Some(8);
    timing.counters.llm_wait = Duration::from_millis(25);
    absorb(&mut timing, &mut totals);
    assert_eq!(totals.counters.tokens_out, Some(8));
    assert_eq!(totals.counters.llm_wait, Duration::from_millis(25));
}

fn absorb_sums_estimated_dollars_across_slices() {
    let mut totals = Ledger::default();
    let mut timing = RunTiming {
        token_cost_rates: TokenCostRates {
            usd_per_megatoken_in: 1_000.0,
            ..TokenCostRates::default()
        },
        ..timing_with(RunCounters {
            tokens_in: Some(1_000_000),
            ..RunCounters::default()
        })
    };
    absorb(&mut timing, &mut totals);
    timing.counters.tokens_in = Some(2_000_000);
    absorb(&mut timing, &mut totals);
    let cost = totals.cost.expect("cost");
    assert!((cost.input - 2_000.0).abs() < 1e-9, "input={}", cost.input);
    assert!((cost.total - 2_000.0).abs() < 1e-9, "total={}", cost.total);
}

fn footnote_lines_use_process_wall_and_summed_tokens() {
    let totals = Ledger {
        counters: RunCounters {
            llm_wait: Duration::from_millis(1500),
            tokens_in: Some(15),
            steps: 2,
            ..RunCounters::default()
        },
        cost: Some(crate::run_timing::cost_breakdown::CostBreakdown {
            input: 0.5,
            total: 0.5,
            ..Default::default()
        }),
    };
    let json = super::footnotes_value(&totals, 2500);
    let timing = format_timing_stdout_line_from_json(&json);
    let cost = format_cost_stdout_line_from_json(&json);
    assert!(timing.contains("wall = 2.5s"), "{timing}");
    assert!(timing.contains("llm_wait = 1.5s"), "{timing}");
    assert!(cost.contains("steps = 2"), "{cost}");
    assert!(cost.contains("tokens_in = 15"), "{cost}");
    assert!(cost.contains("cost_tot = 0.5000"), "{cost}");
}

fn missing_usage_stays_na_on_the_cost_line() {
    let json = super::footnotes_value(&Ledger::default(), 0);
    let cost = format_cost_stdout_line_from_json(&json);
    assert!(cost.contains("tokens_in = n/a"), "{cost}");
    assert!(cost.contains("cost_tot = n/a"), "{cost}");
}

fn attach_syncs_the_cursor_to_carried_tokens() {
    let mut slot = None;
    let first = crate::run_timing::attach_new_run_timing(&mut slot, "cursor:auto");
    first.lock().expect("lock").counters.tokens_in = Some(10);
    let second = crate::run_timing::attach_new_run_timing(&mut slot, "cursor:auto");
    let cursor_tokens = {
        let guard = second.lock().expect("lock");
        assert_eq!(guard.counters.tokens_in, Some(10));
        assert_eq!(guard.ledger_cursor.counters.tokens_in, Some(10));
        let tokens = super::snapshot(&guard).counters.tokens_in;
        drop(guard);
        tokens
    };
    assert_eq!(cursor_tokens, Some(10));
}

fn capture_emit(arm: bool) -> String {
    crate::output::enable_stdout_capture();
    if arm {
        super::arm_process_footnotes();
    }
    super::emit_process_footnotes_if_armed();
    crate::output::take_captured_stdout()
}

fn armed_emit_prints_timing_and_cost_outside_dm_mode() {
    let _guard = crate::output::STDOUT_LOG_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _dm = crate::output::DO_DM_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    use crate::output::{StdoutMode, set_stdout_mode, stdout_mode};
    crate::output::set_stdout_log_path(None);
    let dm_markdown = StdoutMode::DmOnly { markdown: true };
    set_stdout_mode(dm_markdown);
    let text = capture_emit(true);
    let second = capture_emit(false);
    assert_eq!(
        stdout_mode(),
        dm_markdown,
        "footnotes must restore the DM mode"
    );
    set_stdout_mode(StdoutMode::Silent);
    let suppressed = capture_emit(true);
    set_stdout_mode(dm_markdown);
    let restored = capture_emit(true);
    set_stdout_mode(StdoutMode::Normal);
    assert!(text.contains("TIMING:"), "{text}");
    assert!(text.contains("COST:"), "{text}");
    assert!(!second.contains("TIMING:"), "{second}");
    assert!(
        !suppressed.contains("TIMING:") && !suppressed.contains("COST:"),
        "{suppressed}"
    );
    assert!(restored.contains("TIMING:"), "{restored}");
    assert!(restored.contains("COST:"), "{restored}");
}

#[test]
fn merged_absorb_sums_new_work_without_recounting_carried_totals() {
    absorb_sums_new_work_without_recounting_carried_totals();
    second_absorb_on_the_same_timer_adds_only_the_increment();
    absorb_sums_estimated_dollars_across_slices();
    footnote_lines_use_process_wall_and_summed_tokens();
    missing_usage_stays_na_on_the_cost_line();
    attach_syncs_the_cursor_to_carried_tokens();
    armed_emit_prints_timing_and_cost_outside_dm_mode();
}
