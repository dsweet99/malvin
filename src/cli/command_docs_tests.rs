use super::{
    MALVIN_OVERVIEW_DOC, ROUTER_DOC, command_doc_markdown, print_doc_to_writer, render_doc,
};
use crate::cli::Cli;
use crate::cli::models_cmd::ModelsArgs;
use crate::cli::{AdminArgs, AdminCommand, Commands};
use clap::Parser;

fn capture_doc(command: Option<&Commands>) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    print_doc_to_writer(command, &mut buf)?;
    Ok(buf)
}

fn subcommand_doc_embeds_have_malvin_heading() {
    let md = command_doc_markdown(&Commands::Admin(AdminArgs {
        command: Some(AdminCommand::Models(ModelsArgs::default())),
    }));
    assert!(md.starts_with("# malvin "));
    assert!(ROUTER_DOC.starts_with("# malvin"));
}

fn print_doc_none_writes_overview_then_router() {
    let out = capture_doc(None).expect("capture");
    let expected = render_doc(&format!("{MALVIN_OVERVIEW_DOC}\n---\n\n{ROUTER_DOC}"));
    assert_eq!(out.as_slice(), expected.as_bytes());
    let text = String::from_utf8(out).expect("utf8");
    assert!(text.starts_with("# malvin "));
    assert!(text.contains(&render_doc(ROUTER_DOC)));
    assert!(!text.contains("{{ env_settings }}"));
    assert!(text.contains("| `MALVIN_ACP_RPC_TIMEOUT_SECS` |"));
    assert!(text.contains("# malvin (default route)"));
}

fn top_level_doc_parses_without_subcommand() {
    let cli = Cli::try_parse_from(["malvin", "--doc"]).expect("parse");
    assert!(cli.shared.doc);
    assert!(cli.command.is_none());
}

fn removed_do_flag_does_not_select_a_doc() {
    let err = Cli::try_parse_from(["malvin", "--do", "--doc"]).expect_err("removed");
    let msg = err.to_string();
    assert!(msg.contains("unexpected") || msg.contains("--do"), "{msg}");
}
fn admin_doc_parses_with_doc_flag_and_print_doc_admin_writes_subcommand_md() {
    {
        let cli = Cli::try_parse_from(["malvin", "admin", "models", "--doc"]).expect("parse");
        assert!(cli.shared.doc);
        match cli.command.as_ref() {
            Some(Commands::Admin(_)) => {}
            _ => panic!("expected Admin"),
        }
    }
    {
        let cmd = Commands::Admin(AdminArgs {
            command: Some(AdminCommand::Models(ModelsArgs::default())),
        });
        let out = capture_doc(Some(&cmd)).expect("capture");
        assert!(out.starts_with(b"# malvin"));
    }
}

fn bare_admin_doc_writes_admin_md() {
    for argv in [["malvin", "admin", "--doc"], ["malvin", "--doc", "admin"]] {
        let cli = Cli::try_parse_from(argv).expect("parse");
        let mut buf = Vec::new();
        super::print_doc_for_cli_to_writer(&cli, &mut buf).expect("write");
        assert!(buf.starts_with(b"# malvin admin\n"), "{argv:?}");
    }
}

fn bare_admin_without_doc_parses_with_no_subcommand() {
    malvin::test_support::test_utils::with_isolated_home(|_| {
        let (cli, _) =
            crate::cli::config_defaults::parse_cli_with_config_defaults(["malvin", "admin"])
                .expect("bare admin parses");
        assert!(matches!(
            cli.command,
            Some(Commands::Admin(AdminArgs { command: None }))
        ));
    });
}

fn malvin_doc_embeds_name_section() {
    let out = capture_doc(None).expect("capture");
    let text = String::from_utf8(out).expect("utf8");
    assert!(
        text.contains("Session names") || text.contains(".malvinconf/names"),
        "doc must describe session names"
    );
    assert!(
        text.contains(".malvinconf/names") || text.contains("already holds"),
        "doc must describe registry or duplicate-name behavior"
    );
    assert!(
        !text.contains("### `--name"),
        "doc must not document removed --name option"
    );
}

/// Every `admin` subcommand, and every subcommand below it, accepts `--doc` before or after
/// it without its required arguments, and selects the admin documentation.
#[test]
fn merged_subcommand_doc_embeds_have_malvin_heading() {
    subcommand_doc_embeds_have_malvin_heading();
    print_doc_none_writes_overview_then_router();
    top_level_doc_parses_without_subcommand();
    removed_do_flag_does_not_select_a_doc();
    admin_doc_parses_with_doc_flag_and_print_doc_admin_writes_subcommand_md();
    bare_admin_doc_writes_admin_md();
    bare_admin_without_doc_parses_with_no_subcommand();
    malvin_doc_embeds_name_section();
}

#[test]
fn doc_parses_for_every_admin_subcommand_without_required_arguments() {
    use clap::CommandFactory;
    let cmd = Cli::command();
    let admin = cmd.find_subcommand("admin").expect("admin");
    let mut paths: Vec<Vec<String>> = Vec::new();
    for sub in admin.get_subcommands() {
        paths.push(vec![sub.get_name().to_string()]);
        for leaf in sub.get_subcommands() {
            paths.push(vec![
                sub.get_name().to_string(),
                leaf.get_name().to_string(),
            ]);
        }
    }
    assert!(paths.contains(&vec!["facts".to_string(), "remove".to_string()]));
    malvin::test_support::test_utils::with_isolated_home(|_| {
        for path in paths {
            let mut after = vec!["malvin".to_string(), "admin".to_string()];
            after.extend(path.iter().cloned());
            after.push("--doc".into());
            let mut before = vec!["malvin".to_string(), "--doc".into(), "admin".into()];
            before.extend(path.iter().cloned());
            for argv in [after, before] {
                let (cli, _) = crate::cli::config_defaults::parse_cli_with_config_defaults(&argv)
                    .unwrap_or_else(|e| panic!("{argv:?}: {e}"));
                let mut buf = Vec::new();
                super::print_doc_for_cli_to_writer(&cli, &mut buf).expect("write");
                assert!(buf.starts_with(b"# malvin admin"), "{argv:?}");
            }
        }
    });
}

#[test]
fn admin_facts_without_doc_still_requires_its_subcommand_and_arguments() {
    malvin::test_support::test_utils::with_isolated_home(|_| {
        for argv in [
            &["malvin", "admin", "facts"][..],
            &["malvin", "admin", "facts", "add"],
            &["malvin", "admin", "facts", "remove"],
        ] {
            assert!(
                crate::cli::config_defaults::parse_cli_with_config_defaults(argv).is_err(),
                "{argv:?}"
            );
        }
    });
}

#[cfg(test)]
#[allow(unused_imports)]
mod kiss_cov_gate_refs {
    use super::super::{doc_text, print_doc_to_writer};

    #[test]
    fn kiss_cov_unit_names() {
        let _ = doc_text(None);
        let mut buf = Vec::new();
        print_doc_to_writer(None, &mut buf).expect("write");
        assert!(!buf.is_empty());
    }
}
