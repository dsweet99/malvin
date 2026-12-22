use clap::{ArgAction, Args};

pub(crate) use super::verbosity::Verbosity;
use malvin::config::malvin_config_file::{DEFAULT_MAX_LOOPS, parse_model_list_cli_arg};
use malvin::config::model_list::ModelList;
pub use malvin::config::{DEFAULT_CLI_MODEL, DEFAULT_MAX_BACKEND_RETRIES};

const QUIET_HELPTEXT: &str = "Only print DMs and the final timing/cost summary";

const VERY_QUIET_HELPTEXT: &str = "Print nothing (-qq)";

const ML_HELPTEXT: &str = "Run the meta-loop N times (positive integer, or inf to repeat forever)";

const MAX_LOOPS_HELPTEXT: &str =
    "Outer-loop budget for the default route and gates-only runs (positive integer)";

pub(crate) fn parse_max_loops(s: &str) -> Result<usize, String> {
    s.parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("--max-loops must be a positive integer, got `{s}`"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MetaLoopCount {
    Times(u64),
    Forever,
}

impl Default for MetaLoopCount {
    fn default() -> Self {
        Self::Times(1)
    }
}

impl std::fmt::Display for MetaLoopCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Times(n) => write!(f, "{n}"),
            Self::Forever => write!(f, "inf"),
        }
    }
}

impl MetaLoopCount {
    #[must_use]
    pub(crate) const fn is_forever(self) -> bool {
        matches!(self, Self::Forever)
    }
}

pub(crate) fn parse_meta_loop_count(s: &str) -> Result<MetaLoopCount, String> {
    if s == "inf" {
        return Ok(MetaLoopCount::Forever);
    }
    let n: u64 = s
        .parse()
        .map_err(|_| format!("--ml must be a positive integer or inf, got `{s}`"))?;
    if n == 0 {
        return Err(format!("--ml must be a positive integer or inf, got `{s}`"));
    }
    Ok(MetaLoopCount::Times(n))
}

/// Options shared across workflows (model, logging, retries, docs).
#[derive(Args, Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct SharedOpts {
    /// Model ids or aliases, comma-separated; try the next model on insufficient funds (including a usage limit or plan upgrade) or a backend that is not installed, which blacklists that model for the rest of the run. May be repeated; each use applies to the prompts that follow it
    #[arg(
        long,
        default_value = DEFAULT_CLI_MODEL,
        value_parser = parse_model_list_cli_arg
    )]
    pub model: ModelList,
    /// Skip the in-process workflow that fills missing or month-old token-cost rates
    #[arg(long, default_value_t = false)]
    pub no_auto_costs: bool,
    /// Look up token-cost rates for the active model now, even if they are recent; with no REQUEST, exit afterwards
    #[arg(long, default_value_t = false, conflicts_with = "no_auto_costs")]
    pub refresh_costs: bool,
    /// Disable delivery of direct messages through the configured `dm.on_emit` hook
    #[arg(long, default_value_t = false)]
    pub no_emit: bool,
    /// Stop after N consecutive identical backend errors, each within 60 s of the previous one
    #[arg(
        long = "max-backend-retries",
        alias = "max-acp-retries",
        value_name = "N",
        default_value_t = DEFAULT_MAX_BACKEND_RETRIES
    )]
    pub max_backend_retries: std::num::NonZeroU32,
    /// Print built-in documentation and exit
    #[arg(long, global = true, default_value_t = false)]
    pub doc: bool,
    /// Print full advice for TAG, or list tags if TAG is omitted (no run logs)
    #[arg(
        long,
        value_name = "TAG",
        num_args = 0..=1,
        default_missing_value = "",
        conflicts_with_all = ["doc", "facts", "credits"]
    )]
    pub advice: Option<String>,
    /// Print the fact with id TAG from ~/.malvinconf/facts.jsonl, or list facts if TAG is omitted (no run logs)
    #[arg(
        long,
        value_name = "TAG",
        num_args = 0..=1,
        default_missing_value = "",
        hide = true,
        conflicts_with_all = ["doc", "credits"]
    )]
    pub facts: Option<String>,
    /// Print credits for ideas malvin builds on and exit (no run logs)
    #[arg(long, default_value_t = false, conflicts_with = "doc")]
    pub credits: bool,
    /// Run every REQUEST this many times (as if re-invoking the same command line)
    #[arg(
        long = "ml",
        value_name = "N",
        default_value_t = MetaLoopCount::Times(1),
        value_parser = parse_meta_loop_count,
        help = ML_HELPTEXT
    )]
    pub ml: MetaLoopCount,
    /// Run on a remote machine, as PROVIDER:SERVICE[KEY=VALUE,...] (see `malvin admin remotes`; `[aliases.remotes]` names work too)
    #[arg(
        long,
        value_name = "REMOTE",
        value_parser = [malvin::modal_run::MODAL_REMOTE_ID],
        hide_possible_values = true
    )]
    pub remote: Option<String>,
}

/// Options that apply only to default-route / gates-only loops.
#[derive(Args, Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct RouterOpts {
    /// Only print DMs and the final timing/cost summary. Repeat the short flag (`-qq`) to print nothing.
    #[arg(short = 'q', long, action = ArgAction::Count, help = QUIET_HELPTEXT)]
    quiet: u8,
    /// Print nothing (`-qq` is the short form)
    #[arg(long = "very-quiet", default_value_t = false, help = VERY_QUIET_HELPTEXT)]
    very_quiet: bool,
    /// Run workspace quality gates; treat failures as loop or exit criteria. May be repeated; each use applies to the prompts that follow it
    #[arg(short = 'g', long, default_value_t = false)]
    pub gates: bool,
    /// Outer-loop budget for the default route and gates-only runs
    #[arg(
        long = "max-loops",
        default_value_t = DEFAULT_MAX_LOOPS,
        value_parser = parse_max_loops,
        help = MAX_LOOPS_HELPTEXT
    )]
    pub max_loops: usize,
}

impl SharedOpts {
    #[must_use]
    pub(crate) const fn agent_stdout_markdown_enabled(&self) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AgentRouteOpts<'a> {
    pub shared: &'a SharedOpts,
    pub router: &'a RouterOpts,
}

impl RouterOpts {
    #[must_use]
    pub(crate) const fn verbosity(&self) -> Verbosity {
        match (self.quiet, self.very_quiet) {
            (_, true) | (2.., _) => Verbosity::Silent,
            (1, false) => Verbosity::DmOnly,
            (0, false) => Verbosity::Normal,
        }
    }
}

#[cfg(test)]
impl SharedOpts {
    #[must_use]
    pub(crate) fn test_defaults() -> Self {
        Self {
            model: malvin::config::model_id::parse_model_id(malvin::config::DEFAULT_CLI_MODEL)
                .expect("default model")
                .into(),
            no_auto_costs: false,
            refresh_costs: false,
            no_emit: false,
            max_backend_retries: malvin::config::DEFAULT_MAX_BACKEND_RETRIES,
            doc: false,
            advice: None,
            facts: None,
            credits: false,
            ml: MetaLoopCount::Times(1),
            remote: None,
        }
    }
}

#[cfg(test)]
impl RouterOpts {
    #[must_use]
    pub(crate) fn test_defaults() -> Self {
        Self {
            quiet: 0,
            very_quiet: false,
            gates: false,
            max_loops: DEFAULT_MAX_LOOPS,
        }
    }
}

#[cfg(test)]
mod overlay_tests {
    #[test]
    fn creative_flag_is_rejected() {
        use clap::Parser;
        let err = crate::cli::Cli::try_parse_from(["malvin", "--creative", "--doc"])
            .expect_err("removed flag");
        let msg = err.to_string();
        assert!(
            msg.contains("unexpected") || msg.contains("unknown") || msg.contains("--creative"),
            "{msg}"
        );
        assert!(crate::cli::Cli::try_parse_from(["malvin", "--creative=0.6", "task"]).is_err());
    }

    #[test]
    fn ml_flag_defaults_to_one_and_parses_count_or_inf() {
        use clap::Parser;
        let off = crate::cli::Cli::try_parse_from(["malvin", "--doc"]).expect("parse");
        assert_eq!(off.shared.ml, super::MetaLoopCount::Times(1));

        let thrice = crate::cli::Cli::try_parse_from(["malvin", "--ml=3", "--doc"]).expect("parse");
        assert_eq!(thrice.shared.ml, super::MetaLoopCount::Times(3));

        let forever =
            crate::cli::Cli::try_parse_from(["malvin", "--ml=inf", "--doc"]).expect("parse");
        assert!(forever.shared.ml.is_forever());

        assert!(crate::cli::Cli::try_parse_from(["malvin", "--ml=0", "--doc"]).is_err());
        assert!(crate::cli::Cli::try_parse_from(["malvin", "--ml=nope", "--doc"]).is_err());
        assert!(crate::cli::Cli::try_parse_from(["malvin", "--iml", "--doc"]).is_err());
    }

    #[test]
    fn help_lists_ml_count() {
        use clap::CommandFactory;
        let help = crate::cli::Cli::command().render_help().to_string();
        assert!(help.contains("--ml"), "help={help}");
        assert!(!help.contains("--iml"), "help={help}");
        assert!(
            help.contains("inf"),
            "help must say inf repeats forever; got {help}"
        );
    }

    #[test]
    fn help_lists_quiet_and_very_quiet() {
        use clap::CommandFactory;
        let help = crate::cli::Cli::command().render_help().to_string();
        assert!(
            help.contains("Only print DMs and the final timing/cost summary"),
            "quiet help must say what -q prints; got {help}"
        );
        assert!(
            !help.contains("bodies on stdout"),
            "quiet help must drop the old wording; got {help}"
        );
        assert!(
            help.contains("--very-quiet"),
            "help must list --very-quiet; got {help}"
        );
        assert!(
            help.contains("Print nothing (-qq)"),
            "very-quiet help must say Print nothing (-qq); got {help}"
        );
    }
}
