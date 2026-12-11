use super::malvin_config_agent::parse_agent_config;
use super::{AgentConfig, open_malvin_config};
use crate::config::model_id::UNPREFIXED_MODEL_MESSAGE;
use crate::test_support::test_utils::with_isolated_home;
use crate::workspace::support_paths::DEFAULT_CLI_MODEL;
use crate::workspace::workspace_paths::malvin_home_config_path;
use std::collections::BTreeMap;

fn parse_agent(text: &str) -> Result<AgentConfig, String> {
    parse_agent_config(text, &BTreeMap::new())
}
#[test]
fn parse_agent_config_ignores_legacy_model_key_and_parse_agent_config_rejects_bare_model() {
    {
        let text = r#"
        [agent]
        model = "cursor:gpt-5"
        "model-mini" = "openai/gpt-4o"
        "#;
        let agent = parse_agent(text).expect("parse");
        assert_eq!(agent.model.first().canonical(), "cursor:gpt-5");
    }
    {
        let text = r#"
        [agent]
        model = "gpt-5"
        "#;
        let err = parse_agent(text).expect_err("bare");
        assert!(
            err.contains("cursor:") || err.contains("mini:") || err == UNPREFIXED_MODEL_MESSAGE,
            "{err}"
        );
    }
}

#[test]
fn open_malvin_config_leaves_bare_model_on_disk_without_rewrite() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(
            &path,
            r#"mem_limit_gb = 6

[agent]
model = "auto"
max_loops = 5
"#,
        )
        .expect("write");
        let before = std::fs::read_to_string(&path).expect("read before");
        let cfg = open_malvin_config().expect("open must not hard-fail on bare model");
        let after = std::fs::read_to_string(&path).expect("read after");
        assert_eq!(
            before, after,
            "existing config.toml must never be rewritten"
        );
        assert_eq!(cfg.agent.model.first().canonical(), DEFAULT_CLI_MODEL);
        assert!(after.contains("model = \"auto\""));
    });
}

#[test]
fn open_malvin_config_writes_prefixed_model_on_fresh_init() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        assert!(!path.exists());
        open_malvin_config().expect("open");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(
            text.contains("model = [\"cursor:auto\"]"),
            "expected prefixed model in config, got:\n{text}"
        );
        assert!(!text.contains("model-mini"));
        assert!(!text.contains("max_loops"));
        assert!(!text.contains("disable_rpi"));
    });
}

#[test]
fn parse_agent_config_reads_values_with_prefixed_default_shape() {
    let text = r#"
[agent]
model = "cursor:gpt-5"
max_backend_retries = 5
"#;
    let agent = parse_agent(text).expect("parse");
    assert_eq!(
        agent,
        AgentConfig {
            model: crate::config::model_id::parse_model_id("cursor:gpt-5")
                .expect("model")
                .into(),
            model_lite: None,
            max_backend_retries: std::num::NonZeroU32::new(5).unwrap(),
        }
    );
}
