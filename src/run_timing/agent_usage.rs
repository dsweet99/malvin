use super::cost_breakdown::CostBreakdown;
use super::policy::CostPolicy;
use super::state::RunTiming;

pub(super) struct AgentUsageFields {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub reasoning: Option<u64>,
    pub total: Option<u64>,
    pub skip_rate_estimate: bool,
}

pub(super) fn u64_field(
    obj: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<u64> {
    obj.get(key).and_then(serde_json::Value::as_u64)
}

fn f64_field(obj: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<f64> {
    obj.get(key).and_then(serde_json::Value::as_f64)
}

pub(super) fn add_optional_sum(slot: &mut Option<u64>, n: u64) {
    *slot = Some(slot.unwrap_or(0).saturating_add(n));
}

struct FoldedUsage {
    tokens_in: u64,
    input_for_rates: u64,
    output_for_totals: u64,
    cache: (u64, u64),
    reasoning_additive: bool,
    reasoning_n: u64,
}

fn folded_usage(fields: &AgentUsageFields) -> FoldedUsage {
    let input_n = fields.input.unwrap_or(0);
    let output_n = fields.output.unwrap_or(0);
    let cache_read_n = fields.cache_read.unwrap_or(0);
    let cache_write_n = fields.cache_write.unwrap_or(0);
    let reasoning_n = fields.reasoning.unwrap_or(0);
    let reasoning_additive = reasoning_is_additive(fields);
    let output_for_totals = if reasoning_additive {
        output_n.saturating_add(reasoning_n)
    } else {
        output_n
    };
    let (tokens_in, input_for_rates) = folded_input(fields, input_n, (cache_read_n, cache_write_n));
    FoldedUsage {
        tokens_in,
        input_for_rates,
        output_for_totals,
        cache: (cache_read_n, cache_write_n),
        reasoning_additive,
        reasoning_n,
    }
}

fn folded_input(fields: &AgentUsageFields, input_n: u64, cache: (u64, u64)) -> (u64, u64) {
    let (cache_read_n, cache_write_n) = cache;
    if cache_already_in_input(fields) {
        let uncached = input_n
            .saturating_sub(cache_read_n)
            .saturating_sub(cache_write_n);
        (input_n, uncached)
    } else {
        (input_n + cache_read_n + cache_write_n, input_n)
    }
}

pub(super) fn cache_already_in_input(fields: &AgentUsageFields) -> bool {
    let Some(total) = fields.total else {
        return false;
    };
    let cache = fields
        .cache_read
        .unwrap_or(0)
        .saturating_add(fields.cache_write.unwrap_or(0));
    if cache == 0 {
        return false;
    }
    let input = fields.input.unwrap_or(0);
    let output = fields.output.unwrap_or(0);
    let reasoning = fields.reasoning.unwrap_or(0);
    let plain = input.saturating_add(output);
    let with_reasoning = plain.saturating_add(reasoning);
    let excludes_cache = plain == total || with_reasoning == total;
    let includes_cache =
        plain.saturating_add(cache) == total || with_reasoning.saturating_add(cache) == total;
    excludes_cache && !includes_cache
}

pub(super) fn reasoning_is_additive(fields: &AgentUsageFields) -> bool {
    let Some(total) = fields.total else {
        return false;
    };
    let reasoning = fields.reasoning.unwrap_or(0);
    if reasoning == 0 {
        return false;
    }
    let input = fields.input.unwrap_or(0);
    let output = fields.output.unwrap_or(0);
    let cache_read = fields.cache_read.unwrap_or(0);
    let cache_write = fields.cache_write.unwrap_or(0);
    let with = input
        .saturating_add(output)
        .saturating_add(cache_read)
        .saturating_add(cache_write)
        .saturating_add(reasoning);
    let without = input
        .saturating_add(output)
        .saturating_add(cache_read)
        .saturating_add(cache_write);
    with == total && with != without
}

pub(super) fn usage_payload_is_observable(
    obj: &serde_json::Map<String, serde_json::Value>,
) -> bool {
    u64_field(obj, "inputTokens").is_some()
        || u64_field(obj, "outputTokens").is_some()
        || u64_field(obj, "cacheReadTokens").is_some()
        || u64_field(obj, "cacheWriteTokens").is_some()
        || u64_field(obj, "reasoningTokens").is_some()
        || reported_cost_usd(obj).is_some()
}

pub(super) fn reported_cost_usd(
    obj: &serde_json::Map<String, serde_json::Value>,
) -> Option<CostBreakdown> {
    let cost = obj.get("costUsd")?.as_object()?;
    let input = f64_field(cost, "input").unwrap_or(0.0);
    let output = f64_field(cost, "output").unwrap_or(0.0);
    let cache_read = f64_field(cost, "cacheRead").unwrap_or(0.0);
    let cache_write = f64_field(cost, "cacheWrite").unwrap_or(0.0);
    let total = f64_field(cost, "total").unwrap_or(input + output + cache_read + cache_write);
    if total == 0.0 && input == 0.0 && output == 0.0 && cache_read == 0.0 && cache_write == 0.0 {
        return None;
    }
    Some(CostBreakdown {
        input,
        output,
        read: cache_read,
        write: cache_write,
        total,
    })
}

impl RunTiming {
    pub(super) fn record_reported_cost_usd(&mut self, cost: CostBreakdown) {
        CostBreakdown::accumulate(&mut self.reported_cost, cost);
        self.tx_count = self.tx_count.saturating_add(1);
    }

    pub(super) fn apply_agent_usage_fields(&mut self, fields: AgentUsageFields) {
        self.usage_tx_count = self.usage_tx_count.saturating_add(1);
        let folded = folded_usage(&fields);
        self.add_folded_token_counts(&fields, &folded);
        self.record_agent_usage_rate_estimate(
            fields.skip_rate_estimate,
            folded.input_for_rates,
            folded.output_for_totals,
            folded.cache,
        );
    }

    fn add_folded_token_counts(&mut self, fields: &AgentUsageFields, folded: &FoldedUsage) {
        if fields.input.is_some() || fields.cache_read.is_some() || fields.cache_write.is_some() {
            add_optional_sum(&mut self.counters.tokens_in, folded.tokens_in);
        }
        if let Some(n) = fields.cache_read {
            add_optional_sum(&mut self.counters.cache_read, n);
        }
        if let Some(n) = fields.cache_write {
            add_optional_sum(&mut self.counters.cache_write, n);
        }
        if fields.output.is_some() || folded.reasoning_additive {
            add_optional_sum(&mut self.counters.tokens_out, folded.output_for_totals);
        }
        if let Some(n) = fields.reasoning.filter(|_| folded.reasoning_n > 0) {
            add_optional_sum(&mut self.counters.reasoning, n);
        }
    }

    fn record_agent_usage_rate_estimate(
        &mut self,
        skip_rate_estimate: bool,
        input_n: u64,
        output_n: u64,
        cache_n: (u64, u64),
    ) {
        let (cache_read_n, cache_write_n) = cache_n;
        if !skip_rate_estimate && matches!(self.cost_policy, CostPolicy::EstimateFromRates) {
            let (cost_in, cost_out, cost_read, cost_write) = self
                .token_cost_rates
                .estimate_components(input_n, output_n, cache_read_n, cache_write_n);
            let estimated =
                CostBreakdown::from_components(cost_in, cost_out, cost_read, cost_write);
            CostBreakdown::accumulate(&mut self.estimated_cost, estimated);
            self.tx_count = self.tx_count.saturating_add(1);
        } else if matches!(self.cost_policy, CostPolicy::Zero) {
            self.tx_count = self.tx_count.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn agent_usage_field_structs_round_trip_values() {
        let fields = AgentUsageFields {
            input: Some(4),
            output: Some(2),
            cache_read: Some(1),
            cache_write: Some(0),
            reasoning: Some(3),
            total: Some(10),
            skip_rate_estimate: true,
        };
        assert!(reasoning_is_additive(&fields));
        assert!(fields.skip_rate_estimate);
        let cost = CostBreakdown::from_components(0.1, 0.2, 0.01, 0.02);
        assert!((cost.total - 0.33).abs() < 1e-12);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn reported_cost_usd_parses_optional_cache_fields() {
        let obj = serde_json::json!({
            "costUsd": {
                "input": 0.1,
                "output": 0.2,
                "total": 0.3
            }
        });
        let cost = reported_cost_usd(obj.as_object().expect("obj")).expect("cost");
        assert_eq!(cost.read, 0.0);
        assert_eq!(cost.write, 0.0);
        assert_eq!(cost.total, 0.3);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn reported_cost_usd_accepts_total_only_payload() {
        let obj = serde_json::json!({
            "costUsd": {
                "total": 0.0042
            }
        });
        let cost = reported_cost_usd(obj.as_object().expect("obj")).expect("cost");
        assert_eq!(cost.total, 0.0042);
        assert_eq!(cost.input, 0.0);
        assert_eq!(cost.output, 0.0);
    }
    #[test]
    fn usage_payload_is_observable_rejects_empty_object_and_usage_payload_is_observable_accepts_token_fields()
     {
        {
            let obj = serde_json::Map::new();
            assert!(!usage_payload_is_observable(&obj));
        }
        {
            let obj = serde_json::json!({ "inputTokens": 1 })
                .as_object()
                .expect("obj")
                .clone();
            assert!(usage_payload_is_observable(&obj));
        }
    }
}

#[cfg(test)]
#[path = "agent_usage_tests.rs"]
mod agent_usage_tests;
