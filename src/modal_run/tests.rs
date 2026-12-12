use serde_json::json;

use super::backend_setup::{preflight, setup_for};
use super::config::{ModalConfig, parse_modal_config, read_config_root, remote_config_text};
use super::credentials::forwarded_env;
use super::image::{
    DEFAULT_BASE, TOOLCHAIN, base_for_host_glibc, crates_io_layer, image_name, image_spec,
    toolchain_commands,
};
use super::options::{ModalOptions, parse_modal_spec};

fn cfg(text: &str, mem: u64) -> Result<ModalConfig, String> {
    parse_modal_config(
        &crate::config::config_toml::parse_toml_document(text).unwrap(),
        mem,
    )
}

fn modal_config_defaults_to_8_gib_and_shrinks_the_remote_cap() {
    let c = cfg("mem_limit_gb = 16", 16).unwrap();
    assert_eq!(
        (c.gpu.as_deref(), c.ncpu, c.memory_gb, c.timeout_s),
        (None, 1, 8, 1800)
    );
    assert_eq!(c.remote_mem_limit_gb(), 6);
    assert!(c.image.is_none() && c.setup.is_empty());
    assert_eq!(c.describe(), "no GPU, 1 CPU, 8 GiB, timeout 30 min");
    assert_eq!(cfg("", 4).unwrap().remote_mem_limit_gb(), 4);
}

fn modal_config_reads_overrides_and_shrinks_the_remote_cap() {
    let text = "[modal]\ngpu = \"A100\"\nncpu = 4\nmem = 8\ntimeout = \"3h\"\nimage = \"python:3.12\"\nsetup = [\"RUN pip install x\"]";
    let c = cfg(text, 16).unwrap();
    assert_eq!(
        (c.gpu.as_deref(), c.ncpu, c.memory_gb, c.timeout_s),
        (Some("A100"), 4, 8, 3 * 3600)
    );
    assert_eq!(c.image.as_deref(), Some("python:3.12"));
    assert_eq!(c.setup, vec!["RUN pip install x".to_string()]);
    assert_eq!(c.remote_mem_limit_gb(), 6);
    let c = cfg("[modal]\ngpu = \"none\"\ntimeout = 45\nncpu = \"2\"", 4).unwrap();
    assert_eq!((c.gpu.as_deref(), c.ncpu, c.timeout_s), (None, 2, 45 * 60));
}

fn modal_config_rejects_bad_values() {
    assert!(
        cfg("[modal]\ntimeout = \"25h\"", 4)
            .unwrap_err()
            .contains("24 hours")
    );
    assert!(
        cfg("[modal]\nncpu = 0", 4)
            .unwrap_err()
            .contains("positive")
    );
    assert!(cfg("[modal]\nmem = 0", 4).unwrap_err().contains("mem `0`"));
    assert!(
        cfg("[modal]\nmemory_gb = 8", 4)
            .unwrap_err()
            .contains("renamed to mem;")
    );
    assert!(
        cfg("[modal]\nmemory = 8", 4)
            .unwrap_err()
            .contains("renamed to mem;")
    );
    assert!(
        cfg("[modal]\ngpu = \"A100:0\"", 4)
            .unwrap_err()
            .starts_with("[modal] gpu")
    );
    assert!(
        cfg("[modal]\ntimeout = 1.5", 4)
            .unwrap_err()
            .contains("string or an integer")
    );
    assert!(
        cfg("[modal]\ncpu = 4", 4)
            .unwrap_err()
            .contains("renamed to ncpu")
    );
    assert!(
        cfg("[modal]\ntimeout_h = 3", 4)
            .unwrap_err()
            .contains("renamed to timeout")
    );
    assert!(
        cfg("[modal]\nsetup = \"RUN x\"", 4)
            .unwrap_err()
            .contains("list")
    );
    assert!(
        cfg("[modal]\nsetup = [1]", 4)
            .unwrap_err()
            .contains("strings")
    );
}

fn cli_suboptions_override_config_defaults() {
    let base = cfg("[modal]\ngpu = \"T4\"\nncpu = 8\ntimeout = 90", 4).unwrap();
    let keep = base.clone().with_options(&ModalOptions::default());
    assert_eq!(keep, base);
    let opts = parse_modal_spec("timeout=90s,gpu=none").unwrap();
    let c = base.with_options(&opts);
    assert_eq!((c.gpu.as_deref(), c.ncpu, c.timeout_s), (None, 8, 90));
    assert_eq!(c.describe(), "no GPU, 8 CPU, 8 GiB, timeout 90 s");
    let c = c.with_options(&parse_modal_spec("mem=32G").unwrap());
    assert_eq!((c.memory_gb, c.remote_mem_limit_gb()), (32, 4));
    assert_eq!(
        c.clone()
            .with_options(&parse_modal_spec("mem=3").unwrap())
            .remote_mem_limit_gb(),
        1
    );
}

fn remote_config_keeps_settings_and_sets_the_cap() {
    let root = crate::config::config_toml::parse_toml_document(
        "theme = \"dark\"\nmem_limit_gb = 16\n[modal]\nmem = \"8GiB\"",
    )
    .unwrap();
    let c = parse_modal_config(&root, 16).unwrap();
    let text = remote_config_text(&root, &c).unwrap();
    let back = crate::config::config_toml::parse_toml_document(&text).unwrap();
    assert_eq!(back["mem_limit_gb"].as_integer(), Some(6));
    assert_eq!(back["theme"].as_str(), Some("dark"));
}

fn read_config_root_treats_a_missing_file_as_empty() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(
        read_config_root(&tmp.path().join("nope.toml"))
            .unwrap()
            .as_table()
            .unwrap()
            .is_empty()
    );
    std::fs::write(tmp.path().join("bad.toml"), "= x").unwrap();
    assert!(read_config_root(&tmp.path().join("bad.toml")).is_err());
    // A real config file is a multi-key document with tables, not a single TOML value.
    let good = tmp.path().join("config.toml");
    std::fs::write(&good, "theme = \"dark\"\n[modal]\nmem = \"8GiB\"\n").unwrap();
    let root = read_config_root(&good).unwrap();
    assert_eq!(root["theme"].as_str(), Some("dark"));
    assert_eq!(root["modal"]["mem"].as_str(), Some("8GiB"));
}

fn image_name_changes_with_every_input() {
    let layers = vec![vec!["RUN a".to_string()]];
    let base = image_name("b", &layers, 1);
    assert!(base.starts_with(&format!("malvin-bin:{}-", env!("CARGO_PKG_VERSION"))));
    assert_eq!(base, image_name("b", &layers, 1));
    assert_ne!(base, image_name("c", &layers, 1));
    assert_ne!(base, image_name("b", &[vec!["RUN b".to_string()]], 1));
    assert_ne!(base, image_name("b", &layers, 2));
}

fn image_spec_layers_toolchain_setup_and_source() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("malvin");
    std::fs::write(&bin, b"binary").unwrap();
    let mut c = cfg("", 4).unwrap();
    c.setup = vec!["RUN extra".to_string()];
    let spec = image_spec(&c, "cursor:auto", Some(bin.clone())).unwrap();
    assert_eq!(spec.base, base_for_host_glibc(spec.min_glibc.as_deref()));
    assert_eq!(
        spec.layers,
        vec![
            toolchain_commands(spec.base == DEFAULT_BASE),
            c.setup.clone()
        ]
    );
    assert_eq!(spec.binary, Some(bin));
    c.image = Some("custom:1".to_string());
    let custom = image_spec(&c, "codex:gpt", None).unwrap();
    assert_eq!(custom.layers.len(), 3);
    assert!(custom.layers[0][0].contains("@openai/codex@"));
    assert_eq!(
        custom.layers[1..],
        [c.setup.clone(), crates_io_layer(env!("CARGO_PKG_VERSION"))]
    );
    assert!(custom.min_glibc.is_none());
    assert_eq!(custom.request(true)["force"], json!(true));
    assert!(crates_io_layer("9.9.9")[1].contains("--version 9.9.9 --locked"));
}

fn base_follows_host_glibc_and_ubuntu_images_install_node() {
    assert_eq!(base_for_host_glibc(None), DEFAULT_BASE);
    assert_eq!(base_for_host_glibc(Some("2.41")), DEFAULT_BASE);
    assert_eq!(base_for_host_glibc(Some("2.42")), "ubuntu:26.04");
    assert_eq!(base_for_host_glibc(Some("2.43")), "ubuntu:26.04");
    assert_eq!(base_for_host_glibc(Some("2.44")), "ubuntu:26.10");
    assert_eq!(base_for_host_glibc(Some("2.45")), "ubuntu:26.10");
    assert_eq!(toolchain_commands(true), vec![TOOLCHAIN.to_string()]);
    let ubuntu = toolchain_commands(false);
    assert!(ubuntu[0].contains("xz-utils") && ubuntu[1].contains("nodejs.org/dist/v22.23.3"));
}

fn forwarded_env_keeps_only_set_provider_credentials() {
    let env = forwarded_env(|k| match k {
        "OPENAI_API_KEY" => Some("sk".to_string()),
        "ANTHROPIC_OAUTH_TOKEN" => Some("oauth-token".to_string()),
        "CURSOR_API_KEY" => Some(" \u{feff} ".to_string()),
        "PATH" => Some("/bin".to_string()),
        _ => None,
    });
    assert_eq!(
        env.keys().collect::<Vec<_>>(),
        vec!["ANTHROPIC_OAUTH_TOKEN", "OPENAI_API_KEY"]
    );
    let all = forwarded_env(|_| Some("set".to_string()));
    for key in [
        "CURSOR_API_KEY",
        "CURSOR_AGENT_API_KEY",
        "AGENT_API_KEY",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "OPENAI_API_KEY",
        "OPENROUTER_API_KEY",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_OAUTH_TOKEN",
        "ANTHROPIC_AUTH_TOKEN",
    ] {
        assert!(all.contains_key(key), "{key}");
    }
}

#[test]
fn merged_modal_config_defaults_to_8_gib_and_shrinks_the_remote_cap() {
    modal_config_defaults_to_8_gib_and_shrinks_the_remote_cap();
    modal_config_reads_overrides_and_shrinks_the_remote_cap();
    modal_config_rejects_bad_values();
    cli_suboptions_override_config_defaults();
    remote_config_keeps_settings_and_sets_the_cap();
    read_config_root_treats_a_missing_file_as_empty();
    image_name_changes_with_every_input();
    image_spec_layers_toolchain_setup_and_source();
    base_follows_host_glibc_and_ubuntu_images_install_node();
    forwarded_env_keeps_only_set_provider_credentials();
}

fn every_pi_provider_key_is_forwarded_to_the_sandbox() {
    let env = forwarded_env(|k| Some(format!("value-of-{k}")));
    for key in [
        "DEEPSEEK_API_KEY",
        "GEMINI_API_KEY",
        "MISTRAL_API_KEY",
        "GROQ_API_KEY",
        "CEREBRAS_API_KEY",
        "XAI_API_KEY",
        "ZAI_API_KEY",
        "FIREWORKS_API_KEY",
        "TOGETHER_API_KEY",
        "MOONSHOT_API_KEY",
        "MINIMAX_API_KEY",
        "HF_TOKEN",
    ] {
        assert_eq!(env.get(key), Some(&format!("value-of-{key}")), "{key}");
    }
}

fn with_modal_home_and_pi_dir(body: impl FnOnce(&std::path::Path, &std::path::Path)) {
    let _g = crate::test_support::test_utils::test_env_lock();
    let home = tempfile::tempdir().unwrap();
    let pi_dir = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join(".modal.toml"), "").unwrap();
    crate::agent_process::with_env(
        "PI_CODING_AGENT_DIR",
        Some(pi_dir.path().to_str().unwrap()),
        || body(home.path(), pi_dir.path()),
    );
}

fn pi_preflight_rejects_a_provider_without_credentials() {
    with_modal_home_and_pi_dir(|home, _| {
        crate::agent_process::with_env("DEEPSEEK_API_KEY", None, || {
            let err = preflight("pi:deepseek/deepseek-chat", home).unwrap_err();
            assert!(
                err.contains("deepseek") && err.contains("DEEPSEEK_API_KEY"),
                "{err}"
            );
        });
    });
}

fn pi_preflight_checks_every_pi_model_in_the_list() {
    with_modal_home_and_pi_dir(|home, _| {
        crate::agent_process::with_env("DEEPSEEK_API_KEY", None, || {
            crate::agent_process::with_env("OPENAI_API_KEY", Some("sk-test"), || {
                let models = "pi:openai/gpt-5,pi:deepseek/deepseek-chat";
                let err = preflight(models, home).unwrap_err();
                assert!(err.contains("DEEPSEEK_API_KEY"), "{err}");
            });
        });
    });
}

fn pi_preflight_accepts_each_local_credential_source() {
    with_modal_home_and_pi_dir(|home, pi_dir| {
        crate::agent_process::with_env("DEEPSEEK_API_KEY", None, || {
            assert!(preflight("pi:ollama/llama3", home).is_ok());
            std::fs::write(
                pi_dir.join("auth.json"),
                r#"{"deepseek":{"type":"api_key","key":"sk-x"}}"#,
            )
            .unwrap();
            assert!(preflight("pi:deepseek/deepseek-chat", home).is_ok());
            std::fs::remove_file(pi_dir.join("auth.json")).unwrap();
        });
        crate::agent_process::with_env("DEEPSEEK_API_KEY", Some("sk-env"), || {
            assert!(preflight("pi:deepseek/deepseek-chat", home).is_ok());
        });
    });
}

fn file_logins_depend_on_the_backend() {
    let _g = crate::test_support::test_utils::test_env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::create_dir_all(home.join(".pi/agent")).unwrap();
    std::fs::write(home.join(".codex/auth.json"), "{}").unwrap();
    std::fs::write(home.join(".pi/agent/auth.json"), "{}").unwrap();
    crate::agent_process::with_env("PI_CODING_AGENT_DIR", None, || {
        assert_eq!(
            setup_for("codex:x").unwrap().login_files(home),
            vec![home.join(".codex/auth.json")]
        );
        assert_eq!(
            setup_for("pi:openai/x").unwrap().login_files(home),
            vec![home.join(".pi/agent/auth.json")]
        );
        assert!(
            setup_for("cursor:auto")
                .unwrap()
                .login_files(home)
                .is_empty()
        );
    });
}

fn preflight_checks_each_backend_credential() {
    let _g = crate::test_support::test_utils::test_env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    std::fs::write(home.join(".modal.toml"), "").unwrap();
    crate::agent_process::with_env("OPENAI_API_KEY", Some(" \u{feff} "), || {
        let err = preflight("codex:gpt-5", home).unwrap_err();
        assert!(
            err.contains("OPENAI_API_KEY") && err.contains(".codex/auth.json"),
            "{err}"
        );
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        std::fs::write(home.join(".codex/auth.json"), "{}").unwrap();
        assert!(preflight("codex:gpt-5", home).is_ok());
    });
    crate::agent_process::with_env("OPENAI_API_KEY", Some("sk-test"), || {
        std::fs::remove_file(home.join(".codex/auth.json")).unwrap();
        assert!(preflight("codex:gpt-5", home).is_ok());
    });
}

fn backend_setup_rejects_unparseable_models() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join(".modal.toml"), "").unwrap();
    assert!(setup_for("gpt-5").is_err());
    assert!(
        preflight("gpt-5", tmp.path())
            .unwrap_err()
            .contains("prefix")
    );
}

fn preflight_names_missing_modal_credentials() {
    let _g = crate::test_support::test_utils::test_env_lock();
    let tmp = tempfile::tempdir().unwrap();
    crate::agent_process::with_env("MODAL_TOKEN_ID", None, || {
        let err = preflight("pi:openai/x", tmp.path()).unwrap_err();
        assert!(
            err.contains("modal setup") && err.contains("MODAL_TOKEN_ID"),
            "{err}"
        );
        std::fs::write(tmp.path().join(".modal.toml"), "").unwrap();
        assert!(preflight("pi:ollama/x", tmp.path()).is_ok());
        crate::agent_process::with_env("CURSOR_API_KEY", None, || {
            crate::agent_process::with_env("CURSOR_AGENT_API_KEY", None, || {
                crate::agent_process::with_env("AGENT_API_KEY", None, || {
                    assert!(
                        preflight("cursor:auto", tmp.path())
                            .unwrap_err()
                            .contains("CURSOR_API_KEY")
                    );
                });
            });
        });
    });
}

#[test]
fn merged_every_pi_provider_key_is_forwarded_to_the_sandbox() {
    every_pi_provider_key_is_forwarded_to_the_sandbox();
    pi_preflight_rejects_a_provider_without_credentials();
    pi_preflight_checks_every_pi_model_in_the_list();
    pi_preflight_accepts_each_local_credential_source();
    file_logins_depend_on_the_backend();
    preflight_checks_each_backend_credential();
    backend_setup_rejects_unparseable_models();
    preflight_names_missing_modal_credentials();
}
