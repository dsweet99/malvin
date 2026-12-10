use super::cost_breakdown::CostBreakdown;
use super::state::RunTiming;

fn input_tokens_for_cost(r: &RunTiming) -> u64 {
    let tokens_in = r.counters.tokens_in.unwrap_or(0);
    let cache_read = r.counters.cache_read.unwrap_or(0);
    let cache_write = r.counters.cache_write.unwrap_or(0);
    tokens_in
        .saturating_sub(cache_read)
        .saturating_sub(cache_write)
}

const fn has_cost_observation(r: &RunTiming) -> bool {
    let c = &r.counters;
    c.tokens_in.is_some()
        || c.tokens_out.is_some()
        || c.cache_read.is_some()
        || c.cache_write.is_some()
        || c.reasoning.is_some()
        || r.tx_count > 0
        || r.reported_cost.is_some()
        || r.estimated_cost.is_some()
}

struct CostSummary {
    breakdown: CostBreakdown,
    tx_count: u64,
    source: Option<&'static str>,
}

impl CostSummary {
    fn to_json(&self) -> serde_json::Value {
        let mut value = self.breakdown.to_json();
        if let Some(map) = value.as_object_mut() {
            map.insert("tx_count".into(), self.tx_count.into());
            if let Some(source) = self.source {
                map.insert("source".into(), source.into());
            }
        }
        value
    }
}

fn merged_breakdown(reported: CostBreakdown, estimated: CostBreakdown) -> CostBreakdown {
    let mut merged = CostBreakdown::from_components(
        reported.input + estimated.input,
        reported.output + estimated.output,
        reported.read + estimated.read,
        reported.write + estimated.write,
    );
    if reported.total > 0.0 {
        merged.total = reported.total + estimated.total;
    }
    merged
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
    let source = match (r.reported_cost, r.estimated_cost) {
        (Some(_), Some(_)) => Some("mixed"),
        (Some(_), None) => Some("reported"),
        (None, Some(_)) => Some("estimated"),
        (None, None) => None,
    };
    let breakdown = if source.is_some() {
        merged_breakdown(
            r.reported_cost.unwrap_or_default(),
            r.estimated_cost.unwrap_or_default(),
        )
    } else {
        rate_breakdown(r)
    };
    Some(CostSummary {
        breakdown,
        tx_count: r.tx_count,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::malvin_config_file::TokenCostRates;

    #[test]
    fn a_reported_total_reaches_cost_tot_and_counts_one_transaction() {
        let mut r = RunTiming::default();
        r.record_agent_usage_if_present(&serde_json::json!({"costUsd": {"total": 0.01}}));
        let stats = cost_stats(&r).expect("stats");
        assert_eq!(stats["tx_count"], 1);
        assert_eq!(stats["source"], "reported");
        assert!((stats["cost_tot"].as_f64().unwrap() - 0.01).abs() < 1e-12);
        assert!(stats.get("unknown_tx_count").is_none());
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
            reported_cost: Some(CostBreakdown::from_components(0.01, 0.02, 0.001, 0.0)),
            tx_count: 1,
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
            reported_cost: Some(CostBreakdown::from_components(0.01, 0.0, 0.0, 0.0)),
            estimated_cost: Some(CostBreakdown::from_components(10.0, 0.0, 0.0, 0.0)),
            tx_count: 2,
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
            .record_agent_usage_if_present(&serde_json::json!({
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
            .record_agent_usage_if_present(&serde_json::json!({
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
            reported_cost: Some(CostBreakdown {
                input: 10.0,
                total: 0.04,
                ..Default::default()
            }),
            tx_count: 1,
            ..Default::default()
        };
        let stats = cost_stats(&r).expect("stats");
        assert!((stats["cost_in"].as_f64().unwrap() - 10.0).abs() < 1e-12);
        assert!((stats["cost_tot"].as_f64().unwrap() - 0.04).abs() < 1e-12);
    }
}
