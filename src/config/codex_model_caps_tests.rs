use super::*;

fn row(id: &str, efforts: &[&str]) -> Value {
    let efforts: Vec<Value> = efforts
        .iter()
        .map(|e| serde_json::json!({ "reasoningEffort": e, "description": "" }))
        .collect();
    serde_json::json!({ "id": id, "supportedReasoningEfforts": efforts })
}

fn caps() -> Vec<CodexModelCaps> {
    [
        row("gpt-6-luna", &["low", "medium", "high", "xhigh", "max"]),
        row(
            "gpt-6-sol",
            &["low", "medium", "high", "xhigh", "max", "ultra"],
        ),
        serde_json::json!({ "id": "bare" }),
    ]
    .iter()
    .filter_map(CodexModelCaps::from_catalog_row)
    .collect()
}

#[test]
fn a_model_rejects_levels_its_catalog_row_does_not_list() {
    let caps = caps();
    let luna = find_codex_model(&caps, "gpt-6-luna").expect("luna");
    let err = luna
        .check_thinking(ThinkingLevel::Ultra)
        .expect_err("luna lacks ultra");
    assert!(
        err.contains("low|medium|high|xhigh|max") && err.contains("`ultra`"),
        "{err}"
    );
    assert!(luna.check_thinking(ThinkingLevel::Max).is_ok());
    let sol = find_codex_model(&caps, "gpt-6-sol").expect("sol");
    assert!(sol.check_thinking(ThinkingLevel::Ultra).is_ok());
}

#[test]
fn off_and_minimal_are_checked_as_the_level_codex_receives() {
    let caps = caps();
    let luna = find_codex_model(&caps, "gpt-6-luna").expect("luna");
    assert!(luna.check_thinking(ThinkingLevel::Off).is_ok());
    assert!(luna.check_thinking(ThinkingLevel::Minimal).is_ok());
}

#[test]
fn a_row_without_listed_efforts_accepts_any_level() {
    let caps = caps();
    let bare = find_codex_model(&caps, "bare").expect("bare");
    assert!(bare.thinking.is_empty());
    assert!(bare.check_thinking(ThinkingLevel::Ultra).is_ok());
}

#[test]
fn family_names_resolve_to_the_first_variant_and_exact_ids_win() {
    let ids = ["gpt-6-luna", "gpt-6-sol", "gpt-6"];
    assert_eq!(resolve_codex_family("gpt-6", &ids), Some("gpt-6"));
    assert_eq!(resolve_codex_family("gpt-6", &ids[..2]), Some("gpt-6-luna"));
    assert_eq!(resolve_codex_family("gpt-7", &ids), None);
    assert_eq!(
        find_codex_model(&caps(), "gpt-6").map(|m| m.id.as_str()),
        Some("gpt-6-luna")
    );
}

#[test]
fn the_cache_round_trips_and_a_missing_cache_reads_as_empty() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        assert!(cached_codex_model_caps().is_empty());
        write_codex_model_caps(&caps()).expect("write");
        assert_eq!(cached_codex_model_caps(), caps());
    });
}
