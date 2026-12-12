use crate::config::agy_model_caps::agy_models_cache_path;
use crate::config::claude_model_caps::claude_models_cache_path;
use crate::config::codex_model_caps::codex_models_cache_path;
use crate::config::model_id::{ModelParam, parse_model_id};
use crate::config::thinking_level::ThinkingLevel;

const CODEX_CACHE: &str = r#"[
    {"id": "gpt-6-luna", "thinking": ["low", "medium", "high", "xhigh", "max"]},
    {"id": "gpt-6-sol", "thinking": ["low", "medium", "high", "xhigh", "max", "ultra"]}
]"#;

const CLAUDE_CACHE: &str = r#"[
    {"value": "opus", "resolvedModel": "claude-opus-5-5", "supportsEffort": true,
     "supportedEffortLevels": ["low", "max"], "supportsFastMode": true},
    {"value": "haiku", "resolvedModel": "claude-haiku-5-5", "supportsEffort": true,
     "supportedEffortLevels": ["low", "max"]}
]"#;

const AGY_CACHE: &str = r#"[
    {"id": "gemini-4-neon", "display": "Gemini 4 Neon", "effort": ["low", "medium", "high", "xhigh"]},
    {"id": "gemini-4-carbon", "display": "Gemini 4 Carbon", "effort": ["low", "medium", "high"]},
    {"id": "gemini-pro-orchestrator", "display": "Orchestrator (Carbon)", "effort": []}
]"#;

fn with_caches(test: impl FnOnce()) {
    crate::test_support::test_utils::with_isolated_home(|_| {
        let codex = codex_models_cache_path();
        std::fs::create_dir_all(codex.parent().expect("dir")).expect("mkdir");
        std::fs::write(&codex, CODEX_CACHE).expect("codex cache");
        std::fs::write(claude_models_cache_path(), CLAUDE_CACHE).expect("claude cache");
        std::fs::write(agy_models_cache_path(), AGY_CACHE).expect("agy cache");
        test();
    });
}

#[test]
fn codex_thinking_is_checked_against_the_cached_catalog() {
    with_caches(|| {
        let err = parse_model_id("codex:gpt-6-luna[thinking=ultra]").expect_err("luna lacks ultra");
        assert!(err.contains("low|medium|high|xhigh|max"), "{err}");
        assert!(parse_model_id("codex:gpt-6-sol[thinking=ultra]").is_ok());
        assert!(
            parse_model_id("codex:gpt-6[thinking=ultra]").is_err(),
            "family resolves to luna"
        );
        assert!(parse_model_id("codex:gpt-6-luna[thinking=off]").is_ok());
        assert!(parse_model_id("codex:unlisted[thinking=ultra]").is_ok());
    });
}

#[test]
fn claude_fast_is_checked_against_the_same_cache_record_as_effort() {
    with_caches(|| {
        assert!(parse_model_id("claude:opus[effort=max,fast=true]").is_ok());
        let err = parse_model_id("claude:haiku[fast=true]").expect_err("haiku lacks fast");
        assert!(err.contains("does not support `fast=true`"), "{err}");
        assert!(parse_model_id("claude:haiku[fast=false]").is_ok());
        assert!(parse_model_id("claude:haiku[effort=high]").is_err());
    });
}

#[test]
fn params_are_typed_once_at_parse_time() {
    with_caches(|| {
        let claude = parse_model_id("claude:opus[effort=low,fast=false]").expect("claude");
        assert_eq!(
            claude.params,
            [
                ModelParam::Effort(ThinkingLevel::Low),
                ModelParam::Fast(false)
            ]
        );
        let codex = parse_model_id("codex:gpt-6-sol[thinking=high,service=flex]").expect("codex");
        assert_eq!(codex.thinking_level(), Some(ThinkingLevel::High));
        assert_eq!(codex.service_param(), Some("flex"));
        assert_eq!(codex.params[0].id(), "thinking");
        assert_eq!(codex.params[0].value_text(), "high");
        assert!(parse_model_id("claude:opus[fast=yes]").is_err());
        assert!(parse_model_id("codex:gpt-6-sol[service=]").is_err());
    });
}

#[test]
fn agy_models_accept_only_cli_effort_levels() {
    // Exercise the CLI effort enum without a catalog cache. A real
    // ~/.malvinconf/agy_models.json would otherwise reject levels a listed
    // model does not advertise (see agy_effort_is_checked_against_the_cached_catalog).
    crate::test_support::test_utils::with_isolated_home(|_| {
        let model = parse_model_id("agy:gemini-4-hydrogen[effort=xhigh]").expect("agy");
        assert_eq!(model.backend, crate::config::model_id::ModelBackend::Agy);
        assert_eq!(model.slug, "gemini-4-hydrogen");
        assert_eq!(model.params, [ModelParam::Effort(ThinkingLevel::Xhigh)]);
        assert_eq!(model.canonical(), "agy:gemini-4-hydrogen[effort=xhigh]");
        assert_eq!(
            parse_model_id("agy:gemini-4-neon").expect("bare").params,
            []
        );
        assert!(parse_model_id("agy:claude-opus-5-5[effort=max]").is_ok());
        let minimal = parse_model_id("agy:gemini-4-neon[effort=minimal]").expect_err("minimal");
        assert!(minimal.contains("low|medium|high|xhigh|max"), "{minimal}");
        let thinking = parse_model_id("agy:gemini-4-neon[thinking=high]").expect_err("thinking");
        assert!(thinking.contains("only support `effort`"), "{thinking}");
        assert!(parse_model_id("agy:").is_err());
    });
}

#[test]
fn agy_effort_is_checked_against_the_cached_catalog() {
    // Live agy rejects unsupported --effort (e.g. neon has no max; orchestrator has none).
    // Claude/Codex fail-fast from cache; agy must too when ~/.malvinconf/agy_models.json is present.
    with_caches(|| {
        let err = parse_model_id("agy:gemini-4-neon[effort=max]").expect_err("neon lacks max");
        assert!(
            err.contains("low|medium|high|xhigh") && err.contains("`max`"),
            "{err}"
        );
        let err = parse_model_id("agy:gemini-4-carbon[effort=xhigh]").expect_err("carbon");
        assert!(err.contains("`xhigh`"), "{err}");
        let err = parse_model_id("agy:gemini-pro-orchestrator[effort=high]").expect_err("orch");
        assert!(err.contains("does not support `effort`"), "{err}");
        assert!(parse_model_id("agy:gemini-4-neon[effort=xhigh]").is_ok());
        assert!(parse_model_id("agy:unlisted[effort=max]").is_ok());
    });
    crate::test_support::test_utils::with_isolated_home(|_| {
        assert!(parse_model_id("agy:gemini-4-neon[effort=max]").is_ok());
    });
}

#[test]
fn agy_rejects_effort_bracket_on_effort_suffixed_slug() {
    // Live `agy` rejects mismatched suffix+effort at spawn time; docs also say the forms
    // cannot be combined. Parse must fail fast like other invalid model params.
    let conflict = parse_model_id("agy:gemini-4-hydrogen-low[effort=high]").expect_err("conflict");
    assert!(
        conflict.contains("gemini-4-hydrogen-low") && conflict.contains("effort"),
        "{conflict}"
    );
    let redundant = parse_model_id("agy:gemini-4-hydrogen-low[effort=low]").expect_err("redundant");
    assert!(redundant.contains("effort"), "{redundant}");
    assert!(parse_model_id("agy:gemini-4-hydrogen-low").is_ok());
    assert!(parse_model_id("agy:gemini-4-hydrogen[effort=low]").is_ok());
}

#[test]
fn agy_effort_suffix_is_checked_against_the_cached_catalog() {
    // Live agy rejects unrecognized effort-suffixed model names (e.g. neon-max).
    // Bracket `[effort=…]` is already cache-checked; the documented suffix spelling must
    // fail fast the same way when the base model is listed in agy_models.json.
    with_caches(|| {
        let err = parse_model_id("agy:gemini-4-neon-max").expect_err("neon lacks max");
        assert!(
            err.contains("low|medium|high|xhigh") && err.contains("`max`"),
            "{err}"
        );
        let err = parse_model_id("agy:gemini-4-carbon-xhigh").expect_err("carbon");
        assert!(err.contains("`xhigh`"), "{err}");
        let err = parse_model_id("agy:gemini-pro-orchestrator-high").expect_err("orch");
        assert!(err.contains("does not support `effort`"), "{err}");
        assert!(parse_model_id("agy:gemini-4-neon-low").is_ok());
        assert!(parse_model_id("agy:gemini-4-neon-xhigh").is_ok());
        assert!(parse_model_id("agy:unlisted-max").is_ok());
    });
    crate::test_support::test_utils::with_isolated_home(|_| {
        assert!(parse_model_id("agy:gemini-4-neon-max").is_ok());
    });
}
