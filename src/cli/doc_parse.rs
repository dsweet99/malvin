use clap::{ArgMatches, Command};

pub(crate) fn parse_matches(
    cmd: Command,
    args: Vec<std::ffi::OsString>,
) -> Result<ArgMatches, clap::Error> {
    let relaxed = without_requirements(cmd.clone());
    cmd.try_get_matches_from(args.clone()).or_else(|error| {
        relaxed
            .try_get_matches_from(args)
            .ok()
            .filter(|m| m.get_flag("doc"))
            .ok_or(error)
    })
}

fn without_requirements(cmd: Command) -> Command {
    let required: Vec<clap::Id> = cmd
        .get_arguments()
        .filter(|arg| arg.is_required_set())
        .map(|arg| arg.get_id().clone())
        .collect();
    let subcommands: Vec<String> = cmd
        .get_subcommands()
        .map(|sub| sub.get_name().to_string())
        .collect();
    let mut cmd = cmd.subcommand_required(false).arg_required_else_help(false);
    for id in required {
        cmd = cmd.mut_arg(id, |arg| arg.required(false));
    }
    for name in subcommands {
        cmd = cmd.mut_subcommand(name, without_requirements);
    }
    cmd
}
