use super::*;
use crate::config::model_caps::LevelSupport;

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
fn a_row_without_listed_efforts_passes_any_level_through() {
    let caps = caps();
    let bare = find_codex_model(&caps, "bare").expect("bare");
    assert_eq!(bare.thinking, LevelSupport::Unknown);
    assert!(bare.check_thinking(ThinkingLevel::Ultra).is_ok());
}

#[test]
fn a_row_with_an_empty_effort_list_rejects_thinking() {
    let none = CodexModelCaps::from_catalog_row(&row("plain", &[])).expect("row");
    assert_eq!(none.thinking, LevelSupport::Unsupported);
    let err = none.check_thinking(ThinkingLevel::Low).expect_err("none");
    assert!(err.contains("does not support `thinking`"), "{err}");
}

#[test]
fn a_cache_from_older_malvin_still_reads_with_its_old_meaning() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        crate::atomic_file::write_json_pretty(
            &codex_models_cache_path(),
            &serde_json::json!([
                { "id": "a", "thinking": ["low"] },
                { "id": "b", "thinking": [] }
            ]),
        )
        .expect("write");
        let caps = cached_codex_model_caps();
        assert_eq!(
            caps[0].thinking,
            LevelSupport::Levels(vec![ThinkingLevel::Low])
        );
        assert_eq!(caps[1].thinking, LevelSupport::Unknown);
    });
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
        let mut caps = caps();
        caps.push(CodexModelCaps::from_catalog_row(&row("plain", &[])).expect("row"));
        write_codex_model_caps(&caps).expect("write");
        assert_eq!(cached_codex_model_caps(), caps);
    });
}
