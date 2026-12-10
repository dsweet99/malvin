use super::{ensure_malvin_config_file, load_malvin_config, open_malvin_config};
use crate::terminal_palette::TerminalTheme;
use crate::test_support::test_utils::with_isolated_home;
use crate::workspace::workspace_paths::malvin_home_config_path;

#[test]
fn ensure_malvin_config_file_and_home_path() {
    with_isolated_home(|_| {
        open_malvin_config().expect("seed");
        let before = std::fs::read_to_string(malvin_home_config_path()).expect("read");
        ensure_malvin_config_file().expect("ensure");
        assert_eq!(
            before,
            std::fs::read_to_string(malvin_home_config_path()).expect("read")
        );
        let path = malvin_home_config_path();
        assert!(path.ends_with(".malvinconf/config.toml"));
        assert!(path.starts_with(crate::user_home_dir()));
    });
}

#[test]
fn open_malvin_config_never_changes_existing_user_mem_limit_gb() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        let user_text = "mem_limit_gb = 6\ntheme = \"light\"\n";
        std::fs::write(&path, user_text).expect("write");
        let cfg = open_malvin_config().expect("open");
        assert_eq!(cfg.mem_limit_gb, 6);
        assert_eq!(cfg.theme, TerminalTheme::Light);
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            user_text,
            "user-edited config.toml must remain byte-identical"
        );
        let _ = open_malvin_config().expect("reopen");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), user_text);
    });
}

#[test]
fn load_malvin_config_does_not_create_missing_file() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        assert!(!path.exists());
        let cfg = load_malvin_config();
        assert!(!path.exists());
        assert_eq!(
            cfg.agent.model.first().canonical(),
            crate::workspace::support_paths::DEFAULT_CLI_MODEL
        );
    });
}

#[test]
fn ensure_malvin_config_file_if_missing_creates_when_absent() {
    use super::ensure_malvin_config_file_if_missing;

    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        assert!(!path.exists());
        ensure_malvin_config_file_if_missing().expect("create");
        assert!(path.is_file());
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("[agent]"));
    });
}

#[test]
fn ensure_malvin_config_file_if_missing_is_noop_when_present() {
    use super::ensure_malvin_config_file_if_missing;

    with_isolated_home(|_| {
        open_malvin_config().expect("seed");
        let path = malvin_home_config_path();
        let before = std::fs::read_to_string(&path).expect("read");
        ensure_malvin_config_file_if_missing().expect("noop");
        assert_eq!(before, std::fs::read_to_string(&path).expect("read again"));
    });
}

#[test]
fn ensure_malvin_config_file_if_missing_heals_empty_file() {
    use super::ensure_malvin_config_file_if_missing;

    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, b"").expect("empty");
        ensure_malvin_config_file_if_missing().expect("heal");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(!text.is_empty());
        assert!(text.contains("[agent]"));
    });
}

#[test]
fn open_malvin_config_heals_empty_file() {
    with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, b"").expect("empty");
        let cfg = open_malvin_config().expect("open");
        assert!(cfg.mem_limit_gb > 0);
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(!text.is_empty());
        assert!(text.contains("[agent]"));
    });
}

#[test]
fn config_created_from_template_keeps_adaptive_mem_limit_default() {
    with_isolated_home(|_| {
        super::ensure_malvin_config_file_if_missing().expect("create");
        assert_eq!(
            load_malvin_config().mem_limit_gb,
            crate::config::mem_limit_config::default_mem_limit_gb()
        );
    });
}

/// Every value written in the template must equal the code default, so that a default lives in one
/// place (the Rust constant) and writing the template to disk never changes behaviour.
#[test]
fn template_values_equal_code_defaults() {
    let mut from_template =
        super::parse_malvin_config(crate::config::malvin_config_io::DEFAULT_MALVIN_CONFIG_TEMPLATE);
    // The template's only deliberate addition: an explicit all-zero rate table for the default
    // model, which marks its costs as configured (see `auto_setup_costs`).
    let rates = std::mem::take(&mut from_template.token_cost_rates);
    assert_eq!(rates.len(), 1);
    assert_eq!(
        rates.get(crate::config::DEFAULT_CLI_MODEL),
        Some(&super::TokenCostRates::default())
    );
    let from_code = super::parse_malvin_config("");
    assert_eq!(from_template, from_code);
}
