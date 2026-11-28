use clap::{Args, Subcommand};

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
