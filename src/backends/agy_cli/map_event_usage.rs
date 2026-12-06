use serde_json::Value;

const USAGE_FIELDS: [(&str, &str); 4] = [
    ("input_tokens", "inputTokens"),
    ("output_tokens", "outputTokens"),
    ("cache_read_tokens", "cacheReadTokens"),
    ("thinking_tokens", "reasoningTokens"),
];

pub(super) fn add_usage(slot: &mut Option<Value>, usage: &Value) {
    let Some(add) = usage_from_agy(usage) else {
        return;
    };
    let total = slot.get_or_insert_with(|| Value::Object(serde_json::Map::new()));
    let Some(total) = total.as_object_mut() else {
        return;
    };
    let Some(add) = add.as_object() else {
        return;
    };
    for (key, value) in add {
        let sum = total.get(key).and_then(Value::as_u64).unwrap_or(0)
            + value.as_u64().unwrap_or(0);
        total.insert(key.clone(), Value::from(sum));
    }
}

pub(super) fn usage_from_agy(usage: &Value) -> Option<Value> {
    let mut mapped = serde_json::Map::new();
    for (wire, key) in USAGE_FIELDS {
        if let Some(count) = usage.get(wire).and_then(Value::as_u64) {
            mapped.insert(key.to_string(), Value::from(count));
        }
    }
    (!mapped.is_empty()).then(|| Value::Object(mapped))
}
