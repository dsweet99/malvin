use super::{ModelList, split_model_list};
use crate::config::malvin_config_file::{parse_agent_config, parse_model_list_cli_arg};
use crate::test_support::test_utils::with_isolated_home;
use std::collections::BTreeMap;

#[test]
fn model_list_keeps_bracket_parameters_together() {
    assert_eq!(
        split_model_list("codex:gpt-5.6[thinking=high,service=priority], claude:sonnet").unwrap(),
        [
            "codex:gpt-5.6[thinking=high,service=priority]",
            "claude:sonnet"
        ]
    );
    for raw in ["", ",grok:auto", "grok:auto,", "grok:auto,,claude:sonnet"] {
        assert!(split_model_list(raw).is_err(), "{raw}");
    }
    assert!(ModelList::new(vec![]).is_err());
}

#[test]
fn config_models_preserve_order_and_expand_aliases() {
    let aliases = BTreeMap::from([("cheap".into(), "grok:auto".into())]);
    let config =
        parse_agent_config("[agent]\nmodel = ['cheap', 'claude:sonnet']", &aliases).unwrap();
    assert_eq!(config.model.first().canonical(), "grok:auto");
    assert_eq!(config.model.cli_value(), "grok:auto,claude:sonnet");
    for value in [
        "[]",
        "['']",
        "['grok:auto', 1]",
        "1",
        "['grok:auto', 'bad']",
    ] {
        assert!(
            parse_agent_config(&format!("[agent]\nmodel = {value}"), &aliases).is_err(),
            "{value}"
        );
    }
}

#[test]
fn cli_models_parse_single_and_multiple_models() {
    with_isolated_home(|_| {
        let single = parse_model_list_cli_arg("grok:auto").unwrap();
        assert_eq!(single.iter().count(), 1);
        let models =
            parse_model_list_cli_arg("codex:gpt-5.6[thinking=high,service=priority],claude:sonnet")
                .unwrap();
        assert_eq!(models.iter().count(), 2);
        assert_eq!(
            models.cli_value(),
            "codex:gpt-5.6[thinking=high,service=priority],claude:sonnet"
        );
        assert!(parse_model_list_cli_arg("grok:auto,bad").is_err());
    });
}

#[test]
fn lite_models_use_the_same_order_aliases_and_validation_as_models() {
    let aliases = BTreeMap::from([("cheap".into(), "grok:auto".into())]);
    let config =
        parse_agent_config("[agent]\nmodel_lite = ['cheap', 'claude:sonnet']", &aliases).unwrap();
    assert_eq!(
        config.model_lite.unwrap().cli_value(),
        "grok:auto,claude:sonnet"
    );
    assert!(
        parse_agent_config("[agent]", &aliases)
            .unwrap()
            .model_lite
            .is_none()
    );
    assert_eq!(
        parse_agent_config("[agent]\nmodel_lite = 'cheap'", &aliases)
            .unwrap()
            .model_lite
            .unwrap()
            .cli_value(),
        "grok:auto"
    );
    for value in ["[]", "['']", "['unknown']", "[1]", "true"] {
        assert!(
            parse_agent_config(&format!("[agent]\nmodel_lite = {value}"), &aliases).is_err(),
            "{value}"
        );
    }
}

const LIST_IN_ID_ERROR: &str = "a model id must not contain `,` or whitespace outside its brackets";

#[test]
fn single_model_id_rejects_list_separator_and_inner_whitespace() {
    use crate::config::model_id::parse_model_id;
    for raw in [
        "claude:opus,grok:auto",
        "grok:auto,claude:opus",
        "claude:opus[effort=high],grok:auto",
        "claude:opus,",
        "claude:op us",
        "claude:op\tus",
        "codex:gpt-5,x",
        "agy:a,b",
        "pi:openrouter/a,b",
        "pi:openai/gpt 5",
        "cursor:auto,claude:opus",
    ] {
        let err = parse_model_id(raw).expect_err(raw);
        assert!(err.contains(LIST_IN_ID_ERROR), "{raw}: {err}");
        assert!(err.contains(&format!("(got `{raw}`)")), "{raw}: {err}");
        assert!(
            err.contains("TOML array") && err.contains("`--model`"),
            "{err}"
        );
    }
    for (raw, canonical) in [
        ("  claude:opus  ", "claude:opus"),
        ("claude:opus [effort=high]", "claude:opus[effort=high]"),
        (
            "grok:claude-opus-5[effort = high, fast=true]",
            "grok:claude-opus-5[effort=high,fast=true]",
        ),
        (
            "pi:openai/gpt-5[thinking=high]",
            "pi:openai/gpt-5[thinking=high]",
        ),
    ] {
        assert_eq!(parse_model_id(raw).expect(raw).canonical(), canonical);
    }
}

#[test]
fn config_string_or_alias_holding_a_model_list_is_rejected() {
    let aliases = BTreeMap::from([("team".into(), "grok:auto,claude:opus".into())]);
    for toml in [
        "[agent]\nmodel = 'claude:opus,grok:auto'",
        "[agent]\nmodel = 'claude:opus , grok:auto'",
        "[agent]\nmodel = ['claude:opus,grok:auto']",
        "[agent]\nmodel_lite = 'claude:opus,grok:auto'",
        "[agent]\nmodel = ['team']",
    ] {
        let err = parse_agent_config(toml, &aliases).expect_err(toml);
        assert!(err.contains(LIST_IN_ID_ERROR), "{toml}: {err}");
    }
}

#[test]
fn config_model_list_survives_the_cli_value_round_trip_to_workers() {
    with_isolated_home(|_| {
        let config = parse_agent_config(
            "[agent]\nmodel = ['codex:gpt-5.6[thinking=high,service=priority]', 'claude:opus', 'grok:auto']",
            &BTreeMap::new(),
        )
        .unwrap();
        let reparsed = parse_model_list_cli_arg(&config.model.cli_value()).unwrap();
        assert_eq!(reparsed, config.model);
    });
}
