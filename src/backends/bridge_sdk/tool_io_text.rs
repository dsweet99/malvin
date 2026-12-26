use serde_json::Value;

pub(crate) const MAX_OUTPUT_BYTES: usize = 8 * 1024;
const NOTE_RESERVE_BYTES: usize = 64;
pub(crate) fn output_text(output: &Value) -> String {
    let blocks = output
        .as_array()
        .or_else(|| output.get("content")?.as_array());
    match (output, blocks) {
        (Value::String(text), _) => text.clone(),
        (_, Some(blocks)) => blocks.iter().map(block_text).collect::<Vec<_>>().join("\n"),
        _ => output.to_string(),
    }
}

fn block_text(block: &Value) -> String {
    let kind = block.get("type").and_then(Value::as_str).unwrap_or("");
    let lower = kind.to_ascii_lowercase();
    if lower.contains("image") || lower.contains("audio") {
        return format!(
            "[{kind} omitted: {} bytes of JSON]",
            block.to_string().len()
        );
    }
    block
        .get("text")
        .and_then(Value::as_str)
        .map_or_else(|| block.to_string(), str::to_string)
}
pub(crate) fn shortened(text: &str) -> Option<String> {
    if text.len() <= MAX_OUTPUT_BYTES {
        return None;
    }
    let half = (MAX_OUTPUT_BYTES - NOTE_RESERVE_BYTES) / 2;
    let head = &text[..text.floor_char_boundary(half)];
    let tail = &text[text.ceil_char_boundary(text.len() - half)..];
    let omitted = text.len() - head.len() - tail.len();
    Some(format!("{head}\n[... {omitted} bytes omitted ...]\n{tail}"))
}

#[cfg(test)]
mod tests {
    use super::{MAX_OUTPUT_BYTES, block_text, output_text, shortened};
    use serde_json::json;

    #[test]
    fn output_text_reads_every_backend_shape() {
        let blocks = json!([{"type": "text", "text": "a"}, {"type": "inputText", "text": "b"}]);
        for (output, text) in [
            (json!("plain"), "plain"),
            (json!(""), ""),
            (json!([]), ""),
            (blocks.clone(), "a\nb"),
            (json!({"content": blocks, "details": {}}), "a\nb"),
            (
                json!({"value": {"exitCode": 0}}),
                r#"{"value":{"exitCode":0}}"#,
            ),
            (json!({"content": "file"}), r#"{"content":"file"}"#),
            (json!(["x"]), r#""x""#),
        ] {
            assert_eq!(output_text(&output), text, "{output}");
        }
    }

    #[test]
    fn media_data_is_replaced_by_its_size() {
        let image = json!({"type": "image", "source": {"data": "QUJD".repeat(5000)}});
        let text = output_text(&json!([image, {"type": "text", "text": "caption"}]));
        assert_eq!(text, format!("{}\ncaption", block_text(&image)),);
        assert!(text.starts_with("[image omitted: 200"), "{text}");
        assert!(text.len() < 100);
    }

    #[test]
    fn text_is_shortened_only_above_the_limit() {
        assert_eq!(shortened(""), None);
        assert_eq!(shortened(&"x".repeat(MAX_OUTPUT_BYTES)), None);
        let long = format!("BEGIN{}END", "x".repeat(MAX_OUTPUT_BYTES));
        let short = shortened(&long).expect("over the limit");
        assert!(short.len() <= MAX_OUTPUT_BYTES);
        assert!(short.starts_with("BEGIN") && short.ends_with("END"));
    }

    #[test]
    fn omitted_byte_count_is_exact_and_characters_stay_whole() {
        for pad in 0..4 {
            let long = "a".repeat(pad) + &"\u{1F980}".repeat(1_000_000);
            let short = shortened(&long).expect("over the limit");
            assert!(short.len() <= MAX_OUTPUT_BYTES, "{}", short.len());
            let (head, rest) = short.split_once("\n[... ").expect("note");
            let (count, tail) = rest.split_once(" bytes omitted ...]\n").expect("note end");
            let omitted: usize = count.parse().expect("count");
            assert_eq!(head.len() + omitted + tail.len(), long.len());
            assert!(long.starts_with(head) && long.ends_with(tail));
        }
    }
}
