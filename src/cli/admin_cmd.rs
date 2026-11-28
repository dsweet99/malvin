use super::admin_args::{AdminArgs, AdminCommand};
use super::facts_cmd::FactsCommand;
#[cfg(test)]
use super::remotes_cmd::RemotesArgs;

pub fn run_admin(args: AdminArgs, current_model: &str) -> Result<(), String> {
    let Some(command) = args.command else {
        return super::commands_help::print_admin_commands_only_help().map_err(|e| e.to_string());
    };
    match command {
        AdminCommand::Models(models) => super::models_cmd::run_models(models, current_model),
        AdminCommand::Remotes(remotes) => {
            super::remotes_cmd::run_remotes(&remotes);
            Ok(())
        }
        AdminCommand::Facts(facts) => {
            let msg = match facts.command {
                Some(FactsCommand::Add(add)) => super::add_fact::add_fact(&add.fields)?,
                Some(FactsCommand::Remove(rm)) => {
                    let fact_id = rm
                        .fact_id
                        .ok_or("malvin admin facts remove: FACT_ID is required")?;
                    super::add_fact::remove_fact(&fact_id)?
                }
                None => {
                    return Err("'malvin admin facts' requires a subcommand: add or remove".into());
                }
            };
            println!("{msg}");
            Ok(())
        }
        AdminCommand::ResetHerdr => {
            malvin::herdr::reset_to_not_working()?;
            malvin::output::print_stdout_line(malvin::output::MALVIN_WHO, "herdr agent released");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AdminArgs, AdminCommand, RemotesArgs};
    use crate::cli::facts_cmd::{FactsArgs, FactsCommand};
    use crate::cli::{Cli, Commands};
    use clap::Parser;

    #[test]
    fn parses_admin_reset_herdr() {
        let cli = Cli::try_parse_from(["malvin", "admin", "reset-herdr"]).expect("parse");
        match cli.command {
            Some(Commands::Admin(AdminArgs {
                command: Some(AdminCommand::ResetHerdr),
            })) => {}
            other => panic!("expected Admin::ResetHerdr, got {other:?}"),
        }
    }

    #[test]
    fn parses_admin_rh_alias_for_reset_herdr() {
        let cli = Cli::try_parse_from(["malvin", "admin", "rh"]).expect("parse");
        match cli.command {
            Some(Commands::Admin(AdminArgs {
                command: Some(AdminCommand::ResetHerdr),
            })) => {}
            other => panic!("expected Admin::ResetHerdr via rh, got {other:?}"),
        }
    }

    #[test]
    fn parses_admin_facts_add_and_remove() {
        let cli = Cli::try_parse_from(["malvin", "admin", "facts", "add", "fact_id=a", "fact=b"])
            .expect("parse");
        match cli.command {
            Some(Commands::Admin(AdminArgs {
                command:
                    Some(AdminCommand::Facts(FactsArgs {
                        command: Some(FactsCommand::Add(args)),
                    })),
            })) => assert_eq!(args.fields, vec!["fact_id=a", "fact=b"]),
            other => panic!("expected Facts::Add, got {other:?}"),
        }
        let cli = Cli::try_parse_from(["malvin", "admin", "facts", "remove", "a"]).expect("parse");
        match cli.command {
            Some(Commands::Admin(AdminArgs {
                command:
                    Some(AdminCommand::Facts(FactsArgs {
                        command: Some(FactsCommand::Remove(args)),
                    })),
            })) => assert_eq!(args.fact_id.as_deref(), Some("a")),
            other => panic!("expected Facts::Remove, got {other:?}"),
        }
        assert!(Cli::try_parse_from(["malvin", "admin", "add-fact", "fact_id=a"]).is_err());
        assert!(Cli::try_parse_from(["malvin", "admin", "facts", "remove"]).is_err());
    }

    #[test]
    fn parses_admin_models() {
        let cli =
            Cli::try_parse_from(["malvin", "admin", "models", "--refresh", "pi:"]).expect("parse");
        match cli.command {
            Some(Commands::Admin(AdminArgs {
                command: Some(AdminCommand::Models(args)),
            })) => {
                assert!(args.refresh);
                assert_eq!(args.words, vec!["pi:".to_string()]);
            }
            other => panic!("expected Admin::Models, got {other:?}"),
        }
    }

    #[test]
    fn parses_admin_remotes() {
        let cli = Cli::try_parse_from(["malvin", "admin", "remotes"]).expect("parse");
        assert!(matches!(
            cli.command,
            Some(Commands::Admin(AdminArgs {
                command: Some(AdminCommand::Remotes(RemotesArgs { refresh: false })),
            }))
        ));
        let cli = Cli::try_parse_from(["malvin", "admin", "remotes", "--refresh"]).expect("parse");
        assert!(matches!(
            cli.command,
            Some(Commands::Admin(AdminArgs {
                command: Some(AdminCommand::Remotes(RemotesArgs { refresh: true })),
            }))
        ));
    }

    #[test]
    fn admin_help_omits_agent_session_flags() {
        use clap::CommandFactory;
        let help = Cli::command()
            .try_get_matches_from(["malvin", "admin", "--help"])
            .expect_err("help")
            .to_string();
        for needle in [
            "--model",
            "--no-force",
            "--no-tenacious",
            "--gates",
            "-g,",
            "--quiet",
            "--verbose",
            "--max-acp-retries",
            "--max-loops",
            "--name",
            "--git",
            "--creative",
            "-b,",
            "--background",
        ] {
            assert!(
                !help.contains(needle),
                "admin help must not present {needle}; got:\n{help}"
            );
        }
        assert!(help.contains("--doc"), "admin keeps --doc; got:\n{help}");
    }

    #[test]
    fn admin_models_help_omits_agent_session_flags() {
        use clap::CommandFactory;
        let help = Cli::command()
            .try_get_matches_from(["malvin", "admin", "models", "--help"])
            .expect_err("help")
            .to_string();
        for needle in [
            "--model",
            "--no-force",
            "--no-tenacious",
            "--gates",
            "-g,",
            "--quiet",
            "--verbose",
            "--max-acp-retries",
            "--max-loops",
            "--name",
            "--git",
            "--creative",
            "-b,",
            "--background",
        ] {
            assert!(
                !help.contains(needle),
                "admin models help must not present {needle}; got:\n{help}"
            );
        }
        assert!(
            help.contains("--refresh"),
            "models keeps --refresh; got:\n{help}"
        );
    }
}
