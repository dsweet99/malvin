use super::*;
use crate::config::model_caps::LevelSupport;

const LISTING: &str = "\
gemini-4-neon-high\tGemini 4 Neon (High)\n\
gemini-4-neon-xhigh\tGemini 4 Neon (XHigh)\n\
gemini-4-neon-medium\tGemini 4 Neon (Medium)\n\
gemini-4-neon-low\tGemini 4 Neon (Low)\n\
gemini-4-carbon-medium\tGemini 4 Carbon (Medium)\n\
gemini-4-carbon-high\tGemini 4 Carbon (High)\n\
gemini-4-carbon-low\tGemini 4 Carbon (Low)\n\
gemini-pro-orchestrator\tOrchestrator (Carbon)\n\
not a row\n";

fn model(slug: &str) -> AgyModelCaps {
    find_agy_model(&parse_agy_model_caps(LISTING), slug)
        .cloned()
        .expect(slug)
}

#[test]
fn groups_effort_variants_and_keeps_bare_models() {
    let caps = parse_agy_model_caps(LISTING);
    assert_eq!(
        caps.iter().map(|m| m.display_row()).collect::<Vec<_>>(),
        [
            (
                "gemini-4-neon".into(),
                "Gemini 4 Neon effort=low|medium|high|xhigh".into()
            ),
            (
                "gemini-4-carbon".into(),
                "Gemini 4 Carbon effort=low|medium|high".into()
            ),
            (
                "gemini-pro-orchestrator".into(),
                "Orchestrator (Carbon)".into()
            ),
        ]
    );
}

#[test]
fn listed_models_accept_only_their_levels() {
    assert!(
        model("gemini-4-neon")
            .check_effort(ThinkingLevel::Xhigh)
            .is_ok()
    );
    let err = model("gemini-4-neon")
        .check_effort(ThinkingLevel::Max)
        .expect_err("neon lacks max");
    assert!(
        err.contains("low|medium|high|xhigh") && err.contains("`max`"),
        "{err}"
    );
    let err = model("gemini-4-carbon")
        .check_effort(ThinkingLevel::Xhigh)
        .expect_err("carbon lacks xhigh");
    assert!(err.contains("`xhigh`"), "{err}");
}

#[test]
fn a_listed_model_without_effort_support_rejects_any_effort() {
    let err = model("gemini-pro-orchestrator")
        .check_effort(ThinkingLevel::High)
        .expect_err("orchestrator has no effort");
    assert!(err.contains("does not support `effort`"), "{err}");
}

#[test]
fn cache_round_trip_and_lookup() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        assert!(cached_agy_model_caps().is_empty());
        let caps = parse_agy_model_caps(LISTING);
        write_agy_model_caps(&caps).expect("write");
        assert_eq!(cached_agy_model_caps(), caps);
        assert!(find_agy_model(&caps, "missing").is_none());
        assert_eq!(
            find_agy_model(&cached_agy_model_caps(), "gemini-4-neon")
                .expect("neon")
                .id,
            "gemini-4-neon"
        );
    });
}

#[test]
fn a_cache_from_older_malvin_still_reads() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        crate::atomic_file::write_json_pretty(
            &agy_models_cache_path(),
            &serde_json::json!([
                { "id": "a", "display": "A", "effort": ["low"] },
                { "id": "b", "display": "B", "effort": [] }
            ]),
        )
        .expect("write");
        let caps = cached_agy_model_caps();
        assert_eq!(
            caps[0].effort,
            LevelSupport::Levels(vec![ThinkingLevel::Low])
        );
        assert_eq!(caps[1].effort, LevelSupport::Unsupported);
    });
}
