use clap::{Args, Subcommand};

pub(crate) const FACTS_DISABLED_MSG: &str = "the facts feature is not enabled";

pub(crate) fn ensure_facts_enabled(facts_enabled: bool) -> Result<(), String> {
    if facts_enabled {
        Ok(())
    } else {
        Err(FACTS_DISABLED_MSG.to_string())
    }
}

fn facts_enabled_in_config() -> Result<(), String> {
    ensure_facts_enabled(malvin::config::malvin_config_file::facts_enabled())
}

pub(crate) fn run_facts_view(tag: &str) -> Result<(), String> {
    facts_enabled_in_config()?;
    if tag.is_empty() {
        super::facts_view::print_facts_list()
    } else {
        super::facts_view::print_fact(tag)
    }
}

pub(crate) fn run_facts_admin(command: Option<FactsCommand>) -> Result<String, String> {
    facts_enabled_in_config()?;
    match command {
        Some(FactsCommand::Add(add)) => super::add_fact::add_fact(&add.fields),
        Some(FactsCommand::Remove(rm)) => {
            let fact_id = rm
                .fact_id
                .ok_or("malvin admin facts remove: FACT_ID is required")?;
            super::add_fact::remove_fact(&fact_id)
        }
        None => Err("'malvin admin facts' requires a subcommand: add or remove".into()),
    }
}

#[derive(Args, Debug, Clone)]
#[command(subcommand_required = true, arg_required_else_help = true)]
pub struct FactsArgs {
    #[command(subcommand)]
    pub command: Option<FactsCommand>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum FactsCommand {
    /// Append a fact; fields are `field_name=value` in any order
    #[command(override_usage = "malvin admin facts add FIELD=VALUE...")]
    Add(AddFactArgs),
    /// Remove the fact with the given id
    #[command(override_usage = "malvin admin facts remove FACT_ID")]
    Remove(RemoveFactArgs),
}

#[derive(Args, Debug, Clone)]
pub struct RemoveFactArgs {
    /// The `fact_id` of the fact to remove
    #[arg(value_name = "FACT_ID", required = true)]
    pub fact_id: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct AddFactArgs {
    #[arg(
        value_name = "FIELD=VALUE",
        required = true,
        num_args = 1..,
        help = format!("Fields as `field_name=value` ({}; symptoms may repeat)", super::fact_record::FIELDS)
    )]
    pub fields: Vec<String>,
}

#[cfg(test)]
mod gate_tests {
    use super::{FACTS_DISABLED_MSG, ensure_facts_enabled};

    #[test]
    fn facts_commands_refuse_when_flag_is_off_without_naming_the_key() {
        assert_eq!(ensure_facts_enabled(true), Ok(()));
        let err = ensure_facts_enabled(false).unwrap_err();
        assert_eq!(err, FACTS_DISABLED_MSG);
        assert!(!err.contains("experimental"));
    }
}
