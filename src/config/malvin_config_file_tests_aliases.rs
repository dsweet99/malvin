use super::parse_malvin_config;
use crate::test_support::test_utils::with_isolated_home;
use crate::workspace::workspace_paths::malvin_home_config_path;
#[test]
fn parse_model_aliases_from_config_and_removed_rpi_agent_model_falls_back_to_default() {
    {
        let cfg = parse_malvin_config(
            r#"
        [aliases.models]
        astra = "pi:openrouter/openai/gpt-astra"
        [agent]
        model = "astra"
        "#,
        );
        assert_eq!(
            cfg.model_aliases.get("astra").map(String::as_str),
            Some("pi:openrouter/openai/gpt-astra")
        );
        assert_eq!(
            cfg.agent.model.first().canonical(),
            "pi:openrouter/openai/gpt-astra"
        );
    }
    {
        let cfg = parse_malvin_config(
            r#"
        disable_rpi = true
        [agent]
        model = "rpi:openai/gpt-4o"
        "#,
        );
        assert_eq!(
            cfg.agent.model.first().canonical(),
            crate::workspace::support_paths::DEFAULT_CLI_MODEL
        );
    }
}

#[test]
fn resolve_model_expands_alias_and_rejects_rpi() {
    let cfg = parse_malvin_config(
        r#"
[aliases.models]
astra = "pi:openrouter/openai/gpt-astra"
localish = "rpi:openai/gpt-4o"
"#,
    );
    assert_eq!(
        cfg.resolve_model("astra").expect("alias").canonical(),
        "pi:openrouter/openai/gpt-astra"
    );
    let err = cfg.resolve_model("localish").expect_err("rpi removed");
    assert!(err.contains("`rpi:` backend removed"), "{err}");
}

#[test]
fn parse_model_cli_arg_uses_home_model_aliases() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(
            &path,
            r#"
[aliases.models]
astra = "cursor:gpt-5"
[agent]
model = "cursor:auto"
"#,
        )
        .expect("write");
        let model = super::parse_model_cli_arg("astra").expect("resolve");
        assert_eq!(model.canonical(), "cursor:gpt-5");
    });
}
#[test]
fn legacy_nicknames_table_is_rejected_with_a_rename_error_and_parse_remote_aliases_from_config() {
    {
        let text = "[nicknames]\nastra = \"cursor:gpt-5\"\n[agent]\nmodel = \"cursor:auto\"\n";
        let err = super::parse_model_aliases(text).expect_err("renamed");
        assert!(err.contains("[aliases.models]"), "{err}");
        assert!(parse_malvin_config(text).model_aliases.is_empty());
    }
    {
        let cfg = parse_malvin_config(
            r#"
        [aliases.models]
        astra = "cursor:gpt-5"
        [aliases.remotes]
        big = " modal:sandbox[gpu=A100,mem=32] "
        [agent]
        model = "astra"
        "#,
        );
        assert_eq!(
            cfg.remote_aliases.get("big").map(String::as_str),
            Some("modal:sandbox[gpu=A100,mem=32]")
        );
        assert_eq!(cfg.agent.model.first().canonical(), "cursor:gpt-5");
    }
}

#[test]
fn remote_alias_names_are_validated() {
    let err = |body: &str| {
        super::parse_remote_aliases(&format!("[aliases.remotes]\n{body}\n")).expect_err(body)
    };
    assert!(err("modal = \"modal:sandbox[gpu=T4]\"").contains("built-in remote"));
    assert!(err("\"modal:sandbox\" = \"modal:sandbox\"").contains("must not contain ':'"));
    assert!(err("\"a[b]\" = \"modal:sandbox\"").contains("must not contain"));
    assert!(err("big = 3").contains("aliases.remotes.big must be a string"));
    assert!(err("big = \"\"").contains("non-empty"));
    let kept = super::parse_model_aliases(
        "[aliases.models]\n\"a:b\" = \"cursor:auto\"\nfast = \"claude:haiku\"\n",
    )
    .expect("one bad entry is skipped, not fatal");
    assert_eq!(kept.keys().collect::<Vec<_>>(), ["fast"]);
    assert!(super::parse_model_aliases("[aliases]\nmodels = 3\n").is_err());
}

fn write_home_config(body: &str) {
    let path = malvin_home_config_path();
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&path, body).expect("write");
}

const RETRIES_ONE: &str = "[agent]\nmodel = \"claude:haiku\"\nmax_backend_retries = 1\n";

#[test]
fn strict_and_lenient_loaders_keep_agent_settings_when_one_alias_is_bad() {
    with_isolated_home(|_| {
        write_home_config(&format!(
            "[aliases.models]\nfast = \"claude:haiku\"\n\"bad:name\" = \"claude:opus\"\n{RETRIES_ONE}"
        ));
        let strict = super::load_agent_config_strict().expect("bad alias is skipped");
        assert_eq!(
            strict.max_backend_retries,
            std::num::NonZeroU32::new(1).unwrap()
        );
        let lenient = super::load_agent_config_lenient().expect("lenient");
        assert_eq!(
            lenient.max_backend_retries,
            std::num::NonZeroU32::new(1).unwrap()
        );
        let model = super::parse_model_cli_arg("fast").expect("valid alias still resolves");
        assert_eq!(model.canonical(), "claude:haiku");
    });
}

#[test]
fn leftover_nicknames_table_is_rejected_by_strict_and_lenient_loaders() {
    with_isolated_home(|_| {
        write_home_config(&format!("{RETRIES_ONE}[nicknames]\nfoo = \"codex:zzz\"\n"));
        for err in [
            super::load_agent_config_strict().expect_err("strict"),
            super::load_agent_config_lenient().expect_err("lenient"),
        ] {
            assert!(err.contains("move its entries there"), "{err}");
        }
    });
}

#[test]
fn lenient_loader_repairs_only_a_bad_agent_model() {
    with_isolated_home(|_| {
        write_home_config("[agent]\nmodel = [\"noprefix\"]\nmax_backend_retries = 1\n");
        assert!(super::load_agent_config_strict().is_err());
        let lenient = super::load_agent_config_lenient().expect("repaired");
        assert_eq!(
            lenient.max_backend_retries,
            std::num::NonZeroU32::new(1).unwrap()
        );
    });
}

#[test]
fn one_bad_alias_entry_is_skipped_and_the_rest_are_kept() {
    let cfg = parse_malvin_config(
        "[aliases.remotes]\nmodal = \"modal:sandbox\"\ngpu1 = \"modal:sandbox[gpu=T4]\"\n[aliases.models]\n\"a:b\" = \"cursor:auto\"\nastra = \"cursor:gpt-5\"\n",
    );
    assert_eq!(cfg.remote_aliases.keys().collect::<Vec<_>>(), ["gpu1"]);
    assert_eq!(cfg.model_aliases.keys().collect::<Vec<_>>(), ["astra"]);
}

#[test]
fn load_aliases_read_home_config() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(
            &path,
            "[aliases.remotes]\nbig = \"modal:sandbox[gpu=A100]\"\n[aliases.models]\nastra = \"cursor:gpt-5\"\n[agent]\nmodel = \"cursor:auto\"\n",
        )
        .expect("write");
        let remotes = super::load_remote_aliases();
        assert_eq!(
            remotes.get("big").map(String::as_str),
            Some("modal:sandbox[gpu=A100]")
        );
        let models = super::load_model_aliases();
        assert_eq!(
            models.get("astra").map(String::as_str),
            Some("cursor:gpt-5")
        );
    });
}
