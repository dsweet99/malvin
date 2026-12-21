use super::*;
use crate::config::thinking_level::ThinkingLevel;

fn parse_cursor_and_pi() {
    let c = parse_model_id("grok:auto").expect("cursor");
    assert_eq!(c.backend, ModelBackend::Cursor);
    assert_eq!(c.canonical(), "grok:auto");
    assert!(c.params.is_empty());
    let npm = parse_model_id("pi:openai/gpt-4o").expect("npm pi");
    assert!(npm.is_pi());
    assert!(!c.is_pi());
    assert_eq!(npm.canonical(), "pi:openai/gpt-4o");
    assert_eq!(npm.pi_provider_and_model(), Some(("openai", "gpt-4o")));
    let pi_nested = parse_model_id("pi:openrouter/anthropic/claude-3-haiku").expect("pi nested");
    assert_eq!(
        pi_nested.pi_provider_and_model(),
        Some(("openrouter", "anthropic/claude-3-haiku"))
    );
    let local = parse_model_id("pi:local/whatever_model_name").expect("local alias");
    assert_eq!(local.canonical(), "pi:local/whatever_model_name");
    assert_eq!(
        local.pi_provider_and_model(),
        Some(("ollama", "whatever_model_name"))
    );
    let local_nested = parse_model_id("pi:local/ollama/qwen2.5:1.5b").expect("local nested");
    assert_eq!(local_nested.canonical(), "pi:local/ollama/qwen2.5:1.5b");
    assert_eq!(
        local_nested.pi_provider_and_model(),
        Some(("ollama", "qwen2.5:1.5b"))
    );
    let codex = parse_model_id("codex:gpt-5.6").expect("codex");
    assert!(codex.is_codex());
    assert_eq!(codex.canonical(), "codex:gpt-5.6");

    let claude = parse_model_id("claude:sonnet").expect("claude");
    assert!(claude.is_claude());
    assert_eq!(claude.canonical(), "claude:sonnet");
    assert!(parse_model_id("claude:sonnet[thinking=high]").is_err());
    let tuned = parse_model_id("claude:opus[effort=high,fast=true]").expect("claude params");
    assert_eq!(tuned.canonical(), "claude:opus[effort=high,fast=true]");
    assert!(parse_model_id("claude:opus[effort=bogus]").is_err());
}

fn parse_bracket_overrides() {
    let c = parse_model_id("grok:claude-opus-5[effort=high,fast=true]").expect("cursor params");
    assert_eq!(c.slug, "claude-opus-5");
    assert_eq!(
        c.params,
        vec![
            ModelParam::Passthrough {
                id: "effort".into(),
                value: "high".into(),
            },
            ModelParam::Passthrough {
                id: "fast".into(),
                value: "true".into(),
            },
        ]
    );
    assert_eq!(c.canonical(), "grok:claude-opus-5[effort=high,fast=true]");
    assert_eq!(
        c.cursor_bridge_model(),
        "claude-opus-5[effort=high,fast=true]"
    );
    let pi = parse_model_id("pi:openai/gpt-4o[thinking=high]").expect("pi thinking");
    assert_eq!(pi.slug, "openai/gpt-4o");
    assert_eq!(pi.thinking_level(), Some(ThinkingLevel::High));
    assert_eq!(pi.canonical(), "pi:openai/gpt-4o[thinking=high]");
    let codex = parse_model_id("codex:gpt-5.6[thinking=high,service=priority]").expect("codex");
    assert_eq!(codex.slug, "gpt-5.6");
    assert_eq!(codex.thinking_level(), Some(ThinkingLevel::High));
    assert_eq!(codex.service_param(), Some("priority"));
    assert_eq!(
        codex.canonical(),
        "codex:gpt-5.6[thinking=high,service=priority]"
    );
    assert!(
        parse_model_id("codex:gpt-5.6[fast=true]")
            .expect_err("codex only thinking/service")
            .contains("thinking")
    );
    assert_eq!(
        parse_model_id("codex:gpt-5.6[thinking=off]")
            .expect("shared thinking vocabulary")
            .thinking_level(),
        Some(ThinkingLevel::Off)
    );
    assert_eq!(
        parse_model_id("pi:openai/gpt-4o[thinking=ultra]")
            .expect("shared thinking vocabulary")
            .thinking_level(),
        Some(ThinkingLevel::Ultra)
    );
    assert!(
        parse_model_id("grok:opus[")
            .expect_err("unbalanced")
            .contains(']')
    );
    assert!(
        parse_model_id("pi:openai/gpt-4o[fast=true]")
            .expect_err("pi only thinking")
            .contains("thinking")
    );
    assert!(
        parse_model_id("pi:openai/gpt-4o[thinking=nope]")
            .expect_err("bad level")
            .contains("thinking")
    );
}

fn format_and_split_bracket_params_helpers() {
    assert_eq!(format_bracket_params(&[]), "");
    let params = vec![
        ModelParam::Effort(ThinkingLevel::High),
        ModelParam::Fast(true),
    ];
    assert_eq!(format_bracket_params(&params), "[effort=high,fast=true]");
    let (base, parsed) = split_bracket_params("claude-opus-5[effort=high,fast=true]").expect("ok");
    assert_eq!(base, "claude-opus-5");
    assert_eq!(
        parsed,
        vec![
            ("effort".into(), "high".into()),
            ("fast".into(), "true".into())
        ]
    );
    assert_eq!(split_bracket_params("bare").expect("bare").0, "bare");
    assert!(split_bracket_params("x[a=1,b]").is_err());
    assert!(split_bracket_params("x[=1]").is_err());
    assert!(split_bracket_params("x[a=]").is_err());
    assert!(split_bracket_params("x[a=1,]").is_err());
    assert!(split_bracket_params("[a=1]").is_err());
    let empty_brackets = split_bracket_params("model[]").expect("empty");
    assert_eq!(empty_brackets.0, "model");
    assert!(empty_brackets.1.is_empty());
}

fn reject_bare_legacy_and_empty_slug() {
    assert!(parse_model_id("auto").is_err());
    assert!(parse_model_id("grok:").is_err());
    assert!(parse_model_id("pi:openai").is_err());
    assert!(
        parse_model_id("prime:openai/gpt-4o")
            .expect_err("legacy prime")
            .contains("prime:")
    );
    assert!(
        parse_model_id("mini:openrouter/x")
            .expect_err("legacy mini")
            .contains("mini:")
    );
    assert!(
        parse_model_id("openrouter:x")
            .expect_err("legacy")
            .contains("pi:openrouter/")
    );
    assert!(
        parse_model_id("local:qwen35_9b_q4")
            .expect_err("legacy")
            .contains("local")
    );
    let err = parse_model_id("rpi:local/ollama/qwen2.5:1.5b").expect_err("rpi removed");
    assert!(
        err.contains("`rpi:` backend removed") && err.contains("pi:local/ollama/"),
        "{err}"
    );
}

fn require_config_and_helpers() {
    assert!(require_config_model("auto").is_err());
    assert_eq!(
        require_config_model("pi:openai/gpt-4o")
            .expect("ok")
            .canonical(),
        "pi:openai/gpt-4o"
    );
    let pi = parse_model_id("pi:openai/gpt-4o").expect("pi");
    assert_eq!(pi.slug, "openai/gpt-4o");
    assert!(pi.is_pi());
    assert!(!parse_model_id("grok:auto").expect("cursor").is_pi());
}

fn model_backend_and_parsed_model_debug() {
    let backend = ModelBackend::Cursor;
    let _ = format!("{backend:?}");
    assert_eq!(backend, ModelBackend::Cursor);
    let parsed = ParsedModel {
        backend: ModelBackend::Pi,
        slug: "openai/gpt-4o".into(),
        params: Vec::new(),
    };
    let clone = parsed.clone();
    assert_eq!(clone, parsed);
    let _ = format!("{parsed:?}");
}

fn parse_canonical_metamorphic_roundtrip() {
    let samples = [
        "grok:auto",
        "  grok:claude-opus-5[effort=high,fast=true]  ",
        "pi:openai/gpt-4o",
        "pi:openrouter/anthropic/claude-3-haiku[thinking=medium]",
        "codex:gpt-5.6[thinking=high,service=priority]",
    ];
    for raw in samples {
        let parsed = parse_model_id(raw).unwrap_or_else(|e| panic!("parse {raw:?}: {e}"));
        let again = parse_model_id(&parsed.canonical()).expect("canonical reparse");
        assert_eq!(again, parsed, "raw={raw:?}");
        assert_eq!(parsed.to_string(), parsed.canonical());
    }
}

fn backend_labels_drain_prefixes_and_provider_split() {
    assert_eq!(ModelBackend::Cursor.label(), "grok");
    assert_eq!(ModelBackend::Pi.label(), "pi");
    assert_eq!(ModelBackend::Codex.label(), "codex");
    assert!(
        ModelBackend::Cursor
            .drain_idle_prefix()
            .contains("bridge timed out")
    );
    assert!(
        ModelBackend::Pi
            .drain_idle_prefix()
            .contains("npm pi rpc timed out")
    );
    assert!(
        ModelBackend::Codex
            .drain_idle_prefix()
            .contains("codex timed out")
    );
    assert!(
        parse_model_id("grok:auto")
            .expect("cursor")
            .pi_provider_and_model()
            .is_none()
    );
    assert!(
        parse_model_id("codex:gpt-5.6")
            .expect("codex")
            .pi_provider_and_model()
            .is_none()
    );
    assert!(parse_model_id("pi:/model").is_err());
    assert!(parse_model_id("pi:provider/").is_err());
    assert!(parse_model_id("").is_err());
    assert_eq!(
        require_config_model("")
            .expect("empty → default")
            .canonical(),
        crate::workspace::support_paths::DEFAULT_CLI_MODEL
    );
    assert_eq!(
        require_config_model("   \t")
            .expect("whitespace → default")
            .canonical(),
        crate::workspace::support_paths::DEFAULT_CLI_MODEL
    );
    assert_eq!(
        require_prefixed_model("grok:auto").expect("ok"),
        "grok:auto"
    );
    assert!(require_prefixed_model("auto").is_err());
}

fn bridge_wire_model_follows_backend_policy() {
    let cursor = parse_model_id("grok:auto[thinking=high]").expect("cursor");
    assert_eq!(
        cursor.backend.bridge_wire_model(&cursor),
        cursor.cursor_bridge_model()
    );
    let npm = parse_model_id("pi:openai/gpt-4o[thinking=low]").expect("npm");
    assert_eq!(npm.backend.bridge_wire_model(&npm), "openai/gpt-4o");
    let codex = parse_model_id("codex:gpt-5.6[service=foo]").expect("codex");
    assert_eq!(codex.backend.bridge_wire_model(&codex), "gpt-5.6");
}

fn bracket_format_split_metamorphic_and_reject_fuzz() {
    let params = vec![
        ModelParam::Thinking(ThinkingLevel::Low),
        ModelParam::Service("flex".into()),
    ];
    let rendered = format_bracket_params(&params);
    let round = parse_model_id(&format!("codex:gpt-5.6{rendered}")).expect("roundtrip");
    assert_eq!(round.slug, "gpt-5.6");
    assert_eq!(round.params, params);

    let rejects = [
        "x[",
        "x[a",
        "[a=1]",
        "x[[a=1]]",
        "x[a=1][b=2]",
        "x[a=1,]",
        "x[=v]",
        "x[k=]",
        "x[noeq]",
        "x[a=1,,b=2]",
        "x]",
        "ab]c",
    ];
    for raw in rejects {
        assert!(
            split_bracket_params(raw).is_err(),
            "expected reject for {raw:?}"
        );
    }
    assert!(
        split_bracket_params("x]")
            .expect_err("unbalanced closer")
            .contains(']')
    );
}

#[test]
fn merged_parse_cursor_and_pi() {
    parse_cursor_and_pi();
    parse_bracket_overrides();
    format_and_split_bracket_params_helpers();
    reject_bare_legacy_and_empty_slug();
    require_config_and_helpers();
    model_backend_and_parsed_model_debug();
    parse_canonical_metamorphic_roundtrip();
    backend_labels_drain_prefixes_and_provider_split();
    bridge_wire_model_follows_backend_policy();
    bracket_format_split_metamorphic_and_reject_fuzz();
}

#[test]
fn every_registered_backend_spec_is_self_consistent() {
    for backend in ModelBackend::ALL {
        let spec = backend.spec();
        assert_eq!(spec.prefix(), format!("{}:", spec.label()));
        assert_eq!(backend.label(), spec.label());
        assert!(spec.drain_idle_prefix().ends_with("timed out"));
        let sample = format!("{}openai/gpt-5", spec.prefix());
        let parsed = spec
            .parse_slug("openai/gpt-5")
            .unwrap_or_else(|e| panic!("{sample}: {e}"));
        assert_eq!(parsed.backend, backend);
        assert_eq!(parse_model_id(&sample).expect("parse"), parsed);
        assert_eq!(parsed.canonical(), sample);
        assert_eq!(backend.bridge_wire_model(&parsed), "openai/gpt-5");
    }
}

#[test]
fn repeated_bracket_key_is_rejected_for_every_backend() {
    for id in [
        "claude:opus[effort=high,effort=low]",
        "claude:opus[fast=true,fast=false]",
        "pi:openai/gpt-4o[thinking=high,thinking=low]",
        "grok:claude-opus-5[effort=high,fast=true,effort=low]",
    ] {
        let err = parse_model_id(id).expect_err(id);
        assert!(err.contains("is given more than once"), "{id}: {err}");
        let unprefixed = id.split_once(':').map_or(id, |(_, rest)| rest);
        assert!(err.contains(unprefixed), "{id}: {err}");
    }
    assert!(parse_model_id("claude:opus[effort=high,fast=true]").is_ok());
}

#[test]
fn cursor_alias_parses_as_grok() {
    let legacy = parse_model_id("cursor:gpt-5[effort=high]").expect("cursor alias id");
    let current = parse_model_id("grok:gpt-5[effort=high]").expect("grok id");
    assert_eq!(legacy, current);
    assert_eq!(legacy.canonical(), "grok:gpt-5[effort=high]");
    assert_eq!(legacy.backend, ModelBackend::Cursor);
    assert!(UNPREFIXED_MODEL_MESSAGE.contains("`grok:`"));
    assert!(!UNPREFIXED_MODEL_MESSAGE.contains("cursor"));
    let err = parse_model_id("cursor:").expect_err("empty slug");
    assert!(!err.contains("cursor"), "alias stays unadvertised: {err}");
}

#[test]
fn identity_key_ignores_override_order_but_canonical_keeps_it() {
    let typed = parse_model_id("claude:opus[fast=true,effort=medium]").unwrap();
    let reversed = parse_model_id("claude:opus[ effort=medium , fast=true ]").unwrap();
    assert_eq!(typed.canonical(), "claude:opus[fast=true,effort=medium]");
    assert_eq!(typed.identity_key(), "claude:opus[effort=medium,fast=true]");
    assert_eq!(reversed.identity_key(), typed.identity_key());
    assert_eq!(
        parse_model_id("claude:opus").unwrap().identity_key(),
        "claude:opus"
    );
    assert_eq!(
        super::model_identity_key(" cursor:gpt-5[fast=true,reasoning_effort=low] "),
        "grok:gpt-5[fast=true,reasoning_effort=low]"
    );
    assert_eq!(
        super::model_identity_key(" not a model id "),
        "not a model id"
    );
}
