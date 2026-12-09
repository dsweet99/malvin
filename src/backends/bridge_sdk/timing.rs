use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::run_timing::RunTiming;

pub fn note_sdk_step(timing: Option<&Arc<Mutex<RunTiming>>>) {
    let Some(t) = timing else {
        return;
    };
    let mut g = t.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    g.counters.steps = g.counters.steps.saturating_add(1);
}

pub fn note_open_turn_usage(timing: Option<&Arc<Mutex<RunTiming>>>, usage: &Value) {
    if let Some(t) = timing {
        t.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .note_open_turn_usage(usage);
    }
}

pub fn clear_open_turn_usage(timing: Option<&Arc<Mutex<RunTiming>>>) {
    if let Some(t) = timing {
        t.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear_open_turn_usage();
    }
}

pub fn record_sdk_usage(timing: Option<&Arc<Mutex<RunTiming>>>, usage: &Value) {
    let Some(t) = timing else {
        return;
    };
    let mut g = t.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    g.record_acp_usage_if_present(usage);
}

pub fn cumulative_usage_delta(slot: &mut Option<Value>, next: &Value) -> Value {
    let prior = slot.replace(next.clone());
    let Some(prior) = prior else {
        return next.clone();
    };
    let (Some(previous), Some(current)) = (prior.as_object(), next.as_object()) else {
        return next.clone();
    };
    let delta = current
        .iter()
        .filter_map(|(key, value)| {
            let current = value.as_u64()?;
            let previous = previous.get(key).and_then(Value::as_u64).unwrap_or(0);
            Some((key.clone(), Value::from(current.saturating_sub(previous))))
        })
        .collect();
    Value::Object(delta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_sdk_step_increments() {
        let t = Arc::new(Mutex::new(RunTiming::default()));
        note_sdk_step(Some(&t));
        assert_eq!(t.lock().unwrap().counters.steps, 1);
    }

    #[test]
    fn cleared_open_turn_usage_is_not_recorded_twice() {
        let t = Arc::new(Mutex::new(RunTiming::default()));
        let usage = serde_json::json!({"inputTokens": 4, "outputTokens": 2});
        note_open_turn_usage(Some(&t), &usage);
        clear_open_turn_usage(Some(&t));
        record_sdk_usage(Some(&t), &usage);
        t.lock().unwrap().record_open_turn_usage();
        assert_eq!(t.lock().unwrap().counters.tokens_out, Some(2));
    }

    #[test]
    fn record_sdk_usage_folds_cache_into_tokens_in() {
        let t = Arc::new(Mutex::new(RunTiming::default()));
        let usage = serde_json::json!({
            "inputTokens": 10,
            "outputTokens": 3,
            "cacheReadTokens": 2,
            "cacheWriteTokens": 1
        });
        record_sdk_usage(Some(&t), &usage);
        let (tokens_in, tokens_out, cache_read, cache_write) = {
            let g = t.lock().unwrap();
            (
                g.counters.tokens_in,
                g.counters.tokens_out,
                g.counters.cache_read,
                g.counters.cache_write,
            )
        };
        assert_eq!(tokens_in, Some(13));
        assert_eq!(tokens_out, Some(3));
        assert_eq!(cache_read, Some(2));
        assert_eq!(cache_write, Some(1));
    }
}
