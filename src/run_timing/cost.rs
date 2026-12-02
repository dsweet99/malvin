use super::tokens::ResponseUsage;

use super::policy::CostPolicy;
use super::cost_breakdown::CostBreakdown;
use super::state::RunTiming;

impl RunTiming {
    pub fn record_completion_cost(&mut self, usage: &ResponseUsage) {
        if matches!(self.cost_policy, CostPolicy::Zero) {
            return;
        }
        match usage.cost {
            Some(c) => self.tx_costs.push(c),
            None if usage.total_tokens.is_some() || usage.prompt_tokens.is_some() => {
                self.unknown_tx_count += 1;
            }
            None => {}
        }
    }
}

fn input_tokens_for_cost(r: &RunTiming) -> u64 {
    let tokens_in = r.counters.tokens_in.unwrap_or(0);
    let cache_read = r.counters.cache_read.unwrap_or(0);
    let cache_write = r.counters.cache_write.unwrap_or(0);
    tokens_in
        .saturating_sub(cache_read)
        .saturating_sub(cache_write)
}

const fn has_reported_cost_components(r: &RunTiming) -> bool {
    r.reported_cost_in.is_some()
        || r.reported_cost_out.is_some()
        || r.reported_cost_read.is_some()
        || r.reported_cost_write.is_some()
}

const fn has_estimated_cost_components(r: &RunTiming) -> bool {
    r.estimated_cost_in.is_some()
        || r.estimated_cost_out.is_some()
        || r.estimated_cost_read.is_some()
        || r.estimated_cost_write.is_some()
}

const fn has_cost_observation(r: &RunTiming) -> bool {
    let c = &r.counters;
    c.tokens_in.is_some()
        || c.tokens_out.is_some()
        || c.cache_read.is_some()
        || c.cache_write.is_some()
        || c.reasoning.is_some()
        || !r.tx_costs.is_empty()
        || has_reported_cost_components(r)
        || has_estimated_cost_components(r)
        || r.unknown_tx_count > 0
}

fn estimated_component_sum(r: &RunTiming) -> f64 {
    r.estimated_cost_in.unwrap_or(0.0)
        + r.estimated_cost_out.unwrap_or(0.0)
        + r.estimated_cost_read.unwrap_or(0.0)
        + r.estimated_cost_write.unwrap_or(0.0)
}

fn merged_total(r: &RunTiming, component_sum: f64) -> f64 {
    match r.reported_cost_total {
        Some(total) if total > 0.0 => total + estimated_component_sum(r),
        _ => component_sum,
    }
}

struct CostSummary {
    breakdown: CostBreakdown,
    tx_count: u64,
    unknown_tx_count: u32,
    source: Option<&'static str>,
}

impl CostSummary {
    fn to_json(&self) -> serde_json::Value {
        let mut value = self.breakdown.to_json();
        if let Some(map) = value.as_object_mut() {
            map.insert("tx_count".into(), self.tx_count.into());
            map.insert("unknown_tx_count".into(), self.unknown_tx_count.into());
            if let Some(source) = self.source {
                map.insert("source".into(), source.into());
            }
        }
        value
    }
}

fn merged_breakdown(r: &RunTiming) -> CostBreakdown {
    let cost_in = r.reported_cost_in.unwrap_or(0.0) + r.estimated_cost_in.unwrap_or(0.0);
    let cost_out = r.reported_cost_out.unwrap_or(0.0) + r.estimated_cost_out.unwrap_or(0.0);
    let cost_read = r.reported_cost_read.unwrap_or(0.0) + r.estimated_cost_read.unwrap_or(0.0);
    let cost_write = r.reported_cost_write.unwrap_or(0.0) + r.estimated_cost_write.unwrap_or(0.0);
    let mut breakdown = CostBreakdown::from_components(cost_in, cost_out, cost_read, cost_write);
    breakdown.total = merged_total(r, breakdown.total);
    breakdown
}

fn rate_breakdown(r: &RunTiming) -> CostBreakdown {
    let (cost_in, cost_out, cost_read, cost_write) = r.token_cost_rates.estimate_components(
        input_tokens_for_cost(r),
        r.counters.tokens_out.unwrap_or(0),
        r.counters.cache_read.unwrap_or(0),
        r.counters.cache_write.unwrap_or(0),
    );
    CostBreakdown::from_components(cost_in, cost_out, cost_read, cost_write)
}

fn cost_summary(r: &RunTiming) -> Option<CostSummary> {
    if !has_cost_observation(r) {
        return None;
    }
    let (breakdown, source) = match (
        has_reported_cost_components(r),
        has_estimated_cost_components(r),
    ) {
        (true, true) => (merged_breakdown(r), Some("mixed")),
        (true, false) => (merged_breakdown(r), Some("reported")),
        (false, true) => (merged_breakdown(r), Some("estimated")),
        (false, false) => (rate_breakdown(r), None),
    };
    Some(CostSummary {
        breakdown,
        tx_count: u64::try_from(r.tx_costs.len()).unwrap_or(u64::MAX),
        unknown_tx_count: r.unknown_tx_count,
        source,
    })
}

pub(crate) fn cost_breakdown(r: &RunTiming) -> Option<CostBreakdown> {
    cost_summary(r).map(|summary| summary.breakdown)
}

#[must_use]
pub fn cost_stats(r: &RunTiming) -> Option<serde_json::Value> {
    cost_summary(r).map(|summary| summary.to_json())
}

pub fn record_completion_cost(
    timing: Option<&std::sync::Arc<std::sync::Mutex<RunTiming>>>,
    usage: &ResponseUsage,
) {
    let Some(t) = timing else {
        return;
    };
    let mut g = t.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    g.record_completion_cost(usage);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::malvin_config_file::TokenCostRates;

    #[test]
    fn cost_stats_include_unknown_tx_metadata() {
        let mut r = RunTiming::default();
        r.record_completion_cost(&ResponseUsage {
            prompt_tokens: Some(1),
            completion_tokens: None,
            total_tokens: Some(1),
            cost: None,
        });
        r.record_completion_cost(&ResponseUsage {
            prompt_tokens: None,
            completion_tokens: None,
            total_tokens: None,
            cost: Some(0.01),
        });
        let stats = cost_stats(&r).expect("stats");
        assert_eq!(stats["tx_count"], 1);
        assert_eq!(stats["unknown_tx_count"], 1);
        assert_eq!(stats["cost_tot"], 0.0);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn cost_stats_rate_times_tokens_components() {
        let mut r = RunTiming {
            token_cost_rates: TokenCostRates {
                usd_per_megatoken_in: 1000.0,
                usd_per_megatoken_out: 2000.0,
                usd_per_megatoken_cache_read: 100.0,
                usd_per_megatoken_cache_write: 500.0,
            },
            ..Default::default()
        };
        r.counters.tokens_in = Some(13);
        r.counters.tokens_out = Some(3);
        r.counters.cache_read = Some(2);
        r.counters.cache_write = Some(1);
        let stats = cost_stats(&r).expect("stats");
        assert!((stats["cost_in"].as_f64().unwrap() - 0.01).abs() < 1e-12);
        assert!((stats["cost_out"].as_f64().unwrap() - 0.006).abs() < 1e-12);
        assert!((stats["cost_read"].as_f64().unwrap() - 0.0002).abs() < 1e-12);
        assert!((stats["cost_write"].as_f64().unwrap() - 0.0005).abs() < 1e-12);
        assert!((stats["cost_tot"].as_f64().unwrap() - 0.0167).abs() < 1e-12);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn cost_stats_prefers_reported_usd_components() {
        let r = RunTiming {
            reported_cost_in: Some(0.01),
            reported_cost_out: Some(0.02),
            reported_cost_read: Some(0.001),
            reported_cost_write: Some(0.0),
            tx_costs: vec![0.031],
            ..Default::default()
        };
        let stats = cost_stats(&r).expect("stats");
        assert_eq!(stats["source"], "reported");
        assert!((stats["cost_tot"].as_f64().unwrap() - 0.031).abs() < 1e-12);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn cost_stats_merges_reported_and_estimated_components() {
        let r = RunTiming {
            reported_cost_in: Some(0.01),
            estimated_cost_in: Some(10.0),
            tx_costs: vec![0.01, 10.0],
            ..Default::default()
        };
        let stats = cost_stats(&r).expect("stats");
        assert_eq!(stats["source"], "mixed");
        assert!((stats["cost_in"].as_f64().unwrap() - 10.01).abs() < 1e-12);
        assert!((stats["cost_tot"].as_f64().unwrap() - 10.01).abs() < 1e-12);
    }

    #[test]
    fn cost_stats_none_when_never_observed() {
        assert!(cost_stats(&RunTiming::default()).is_none());
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn later_session_keeps_earlier_reported_cost() {
        let mut slot = None;
        let first = super::super::lifecycle::attach_new_run_timing(
            &mut slot,
            "pi:openrouter/x-ai/grok-4.6",
        );
        first
            .lock()
            .unwrap()
            .record_acp_usage_if_present(&serde_json::json!({
                "inputTokens": 100,
                "outputTokens": 10,
                "cacheReadTokens": 40,
                "costUsd": {
                    "input": 0.02,
                    "output": 0.01,
                    "cacheRead": 0.004,
                    "cacheWrite": 0.0,
                    "total": 0.034
                }
            }));
        let second = super::super::lifecycle::attach_new_run_timing(
            &mut slot,
            "pi:openrouter/x-ai/grok-4.6",
        );
        second
            .lock()
            .unwrap()
            .record_acp_usage_if_present(&serde_json::json!({
                "inputTokens": 50,
                "outputTokens": 5,
                "cacheReadTokens": 10,
                "costUsd": {
                    "input": 0.01,
                    "output": 0.005,
                    "cacheRead": 0.001,
                    "cacheWrite": 0.0,
                    "total": 0.016
                }
            }));
        let stats = cost_stats(&second.lock().unwrap()).expect("stats");
        assert!((stats["cost_in"].as_f64().unwrap() - 0.03).abs() < 1e-12);
        assert!((stats["cost_out"].as_f64().unwrap() - 0.015).abs() < 1e-12);
        assert!((stats["cost_read"].as_f64().unwrap() - 0.005).abs() < 1e-12);
        assert!((stats["cost_tot"].as_f64().unwrap() - 0.05).abs() < 1e-12);
        assert_eq!(stats["tx_count"], 2);
        let (tokens_out, cache_read) = {
            let held = second.lock().unwrap();
            (held.counters.tokens_out, held.counters.cache_read)
        };
        assert_eq!(tokens_out, Some(15));
        assert_eq!(cache_read, Some(50));
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn billed_total_wins_when_components_are_larger() {
        let r = RunTiming {
            reported_cost_in: Some(10.0),
            reported_cost_total: Some(0.04),
            tx_costs: vec![0.04],
            ..Default::default()
        };
        let stats = cost_stats(&r).expect("stats");
        assert!((stats["cost_in"].as_f64().unwrap() - 10.0).abs() < 1e-12);
        assert!((stats["cost_tot"].as_f64().unwrap() - 0.04).abs() < 1e-12);
    }
}
