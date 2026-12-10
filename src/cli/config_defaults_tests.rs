use super::{
    apply_shared_config_defaults, apply_workspace_config_defaults, global_flag_from_command_line,
    parse_cli_with_config_defaults,
};
use crate::cli::{Cli, SharedOpts};
use clap::{CommandFactory, FromArgMatches};
use malvin::config::malvin_config_file::AgentConfig;

pub(super) fn write_agent_config() {
    let path = malvin::malvin_home_config_path();
    let mut text = std::fs::read_to_string(&path).expect("read");
    if text.contains("[agent]") {
        text = text
            .lines()
            .filter(|line| {
                !line.starts_with("model =")
                    && !line.starts_with("max_loops =")
                    && !line.starts_with("max_loops_code =")
                    && !line.starts_with("max_backend_retries =")
                    && *line != "[agent]"
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    text.push_str("\n[agent]\nmodel = \"cursor:cfg-model\"\nmax_backend_retries = 8\n");
    std::fs::write(&path, text).expect("write");
}

pub(super) fn with_seeded_agent_config(f: impl FnOnce()) {
    malvin::test_support::test_utils::with_isolated_home(|work| {
        let cwd = std::env::current_dir().expect("cwd");
        std::env::set_current_dir(work).expect("chdir");
        malvin::config::malvin_config_file::open_malvin_config().expect("seed");
        write_agent_config();
        f();
        std::env::set_current_dir(cwd).expect("restore cwd");
    });
}

fn write_agent_config_adds_agent_section_to_partial_file() {
    malvin::test_support::test_utils::with_isolated_home(|_| {
        let path = malvin::malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, "mem_limit_gb = 2\n").expect("write");
        write_agent_config();
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("[agent]"));
        assert!(text.contains("model = \"cursor:cfg-model\""));
    });
}

fn flag_and_shared_helpers_detect_and_apply_defaults() {
    let matches = Cli::command().get_matches_from(["malvin", "admin", "models"]);
    assert!(!global_flag_from_command_line(&matches, "model"));

    let agent = AgentConfig {
        model: malvin::config::model_id::parse_model_id("cursor:cfg")
            .expect("model")
            .into(),
        model_lite: None,
        max_backend_retries: std::num::NonZeroU32::new(6).unwrap(),
    };
    let mut shared = SharedOpts {
        model: malvin::config::model_id::parse_model_id("cursor:old")
            .expect("model")
            .into(),
        no_auto_costs: false,
        no_emit: false,
        max_backend_retries: std::num::NonZeroU32::new(1).unwrap(),
        doc: false,
        advice: None,
        facts: None,
        credits: false,
        ml: crate::cli::shared_opts::MetaLoopCount::Times(1),
        remote: None,
    };
    apply_shared_config_defaults(&matches, &mut shared, &agent);
    assert_eq!(shared.model.first().canonical(), "cursor:cfg");
    assert_eq!(
        shared.max_backend_retries,
        std::num::NonZeroU32::new(6).unwrap()
    );
}

fn apply_workspace_config_defaults_overrides_unset_flags_for_gates_only() {
    with_seeded_agent_config(|| {
        let matches = Cli::command().get_matches_from(["malvin", "-g"]);
        let mut cli = Cli::from_arg_matches(&matches).expect("cli");
        apply_workspace_config_defaults(&matches, &mut cli).expect("apply");
        assert_eq!(cli.shared.model.first().canonical(), "cursor:cfg-model");
        assert_eq!(
            cli.shared.max_backend_retries,
            std::num::NonZeroU32::new(8).unwrap()
        );
        assert!(cli.command.is_none());
    });
}

fn apply_workspace_config_defaults_respects_explicit_cli_flags_for_gates_only() {
    with_seeded_agent_config(|| {
        let matches = Cli::command().get_matches_from([
            "malvin",
            "--model",
            "cursor:cli-model",
            "--max-backend-retries",
            "2",
            "-g",
        ]);
        let mut cli = Cli::from_arg_matches(&matches).expect("cli");
        apply_workspace_config_defaults(&matches, &mut cli).expect("apply");
        assert_eq!(cli.shared.model.first().canonical(), "cursor:cli-model");
        assert_eq!(
            cli.shared.max_backend_retries,
            std::num::NonZeroU32::new(2).unwrap()
        );
    });
}

fn apply_workspace_config_defaults_for_admin_command() {
    with_seeded_agent_config(|| {
        let matches = Cli::command().get_matches_from(["malvin", "admin", "models"]);
        let mut cli = Cli::from_arg_matches(&matches).expect("cli");
        apply_workspace_config_defaults(&matches, &mut cli).expect("apply");
        assert_eq!(cli.shared.model.first().canonical(), "cursor:cfg-model");
        assert!(matches!(cli.command, Some(crate::cli::Commands::Admin(_))));
    });
}

fn apply_workspace_config_defaults_for_request_does_not_create_config() {
    malvin::test_support::test_utils::with_isolated_home(|work| {
        let cwd = std::env::current_dir().expect("cwd");
        std::env::set_current_dir(work).expect("chdir");
        let config_path = malvin::malvin_home_config_path();
        assert!(!config_path.exists());
        let matches = Cli::command().get_matches_from(["malvin", "hello"]);
        let mut cli = Cli::from_arg_matches(&matches).expect("cli");
        apply_workspace_config_defaults(&matches, &mut cli).expect("apply");
        assert!(!config_path.exists());
        std::env::set_current_dir(cwd).expect("restore cwd");
    });
}

fn parse_cli_with_config_defaults_gates_only() {
    malvin::test_support::test_utils::with_isolated_home(|work| {
        let cwd = std::env::current_dir().expect("cwd");
        std::env::set_current_dir(work).expect("chdir");
        let (cli, _) = parse_cli_with_config_defaults(["malvin", "-g"]).expect("parse");
        assert!(cli.command.is_none());
        assert!(!cli.has_request());
        assert!(cli.router.gates);
        std::env::set_current_dir(cwd).expect("restore cwd");
    });
}

fn model_list_config_and_cli_override_preserve_order() {
    malvin::test_support::test_utils::with_isolated_home(|_| {
        let path = malvin::malvin_home_config_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "[agent]\nmodel = ['cursor:primary', 'claude:sonnet']\n[aliases.models]\nbackup = 'codex:gpt-5.6'\n").unwrap();
        let (configured, _) = parse_cli_with_config_defaults(["malvin", "task"]).unwrap();
        assert_eq!(
            configured.shared.model.cli_value(),
            "cursor:primary,claude:sonnet"
        );
        let (single, _) =
            parse_cli_with_config_defaults(["malvin", "--model=backup", "task"]).unwrap();
        assert_eq!(single.shared.model.cli_value(), "codex:gpt-5.6");
        let (list, _) =
            parse_cli_with_config_defaults(["malvin", "--model=backup,cursor:auto", "task"])
                .unwrap();
        assert_eq!(list.shared.model.cli_value(), "codex:gpt-5.6,cursor:auto");
    });
}

#[test]
fn merged_write_agent_config_adds_agent_section_to_partial_file() {
    write_agent_config_adds_agent_section_to_partial_file();
    flag_and_shared_helpers_detect_and_apply_defaults();
    apply_workspace_config_defaults_overrides_unset_flags_for_gates_only();
    apply_workspace_config_defaults_respects_explicit_cli_flags_for_gates_only();
    apply_workspace_config_defaults_for_admin_command();
    apply_workspace_config_defaults_for_request_does_not_create_config();
    parse_cli_with_config_defaults_gates_only();
    model_list_config_and_cli_override_preserve_order();
}
