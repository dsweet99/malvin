use super::*;

const LISTING: &str = r#"[
    {"value":"default","resolvedModel":"claude-opus-5-5","supportsEffort":true,
     "supportedEffortLevels":["low","max"]},
    {"value":"opus","resolvedModel":"claude-opus-5-5","supportsEffort":true,
     "supportedEffortLevels":["low","medium","high","xhigh","max"],"supportsFastMode":true},
    {"value":"claude-opus-4-6","resolvedModel":"claude-opus-4-6","supportsEffort":true,
     "supportedEffortLevels":["low","medium","high","max"]},
    {"value":"claude-haiku-4-5-20251001","resolvedModel":"claude-haiku-4-5-20251001"},
    {"value":"listed-only","supportedEffortLevels":["low","max"]},
    {"value":"declared-only","supportsEffort":true},
    {"value":"no-effort","supportsEffort":false}
]"#;

fn model(slug: &str) -> ClaudeModelCaps {
    let caps = parse_claude_model_caps(LISTING);
    find_claude_model(&caps, slug).cloned().expect(slug)
}

#[test]
fn listed_models_accept_only_their_levels() {
    assert!(
        model("claude-opus-4-6")
            .check_effort(ThinkingLevel::Max)
            .is_ok()
    );
    let err = model("claude-opus-4-6")
        .check_effort(ThinkingLevel::Xhigh)
        .expect_err("opus 4.6 lacks xhigh");
    assert!(
        err.contains("low|medium|high|max") && err.contains("`xhigh`"),
        "{err}"
    );
    assert!(model("opus").check_effort(ThinkingLevel::Xhigh).is_ok());
}

#[test]
fn an_exact_id_wins_over_a_resolved_model_match() {
    assert_eq!(model("claude-opus-5-5").id, "default");
    assert_eq!(model("opus").id, "opus");
    assert!(model("opus").check_effort(ThinkingLevel::Medium).is_ok());
}

#[test]
fn a_model_that_declares_no_effort_rejects_any_effort() {
    let err = model("no-effort")
        .check_effort(ThinkingLevel::Low)
        .expect_err("no effort");
    assert!(err.contains("does not support `effort`"), "{err}");
}

#[test]
fn a_model_whose_row_says_nothing_about_effort_passes_any_level_through() {
    let haiku = model("claude-haiku-4-5-20251001");
    assert_eq!(haiku.effort, LevelSupport::Unknown);
    assert!(haiku.check_effort(ThinkingLevel::Low).is_ok());
}

#[test]
fn effort_follows_one_rule_whichever_key_is_present() {
    assert_eq!(
        model("listed-only").effort.levels(),
        [ThinkingLevel::Low, ThinkingLevel::Max]
    );
    assert_eq!(
        model("declared-only").effort.levels(),
        ThinkingLevel::CLAUDE_EFFORT
    );
}

#[test]
fn fast_true_needs_fast_mode_support() {
    assert!(model("opus").check_fast(true).is_ok());
    assert!(model("claude-opus-4-6").check_fast(false).is_ok());
    let err = model("claude-opus-4-6")
        .check_fast(true)
        .expect_err("no fast mode");
    assert!(err.contains("does not support `fast=true`"), "{err}");
}

#[test]
fn unreadable_listings_parse_to_nothing() {
    assert!(parse_claude_model_caps("not json").is_empty());
    assert!(find_claude_model(&parse_claude_model_caps(LISTING), "sonnet").is_none());
    assert!(model("default").is_sdk_default_alias());
}
