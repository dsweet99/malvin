use chrono::{Months, NaiveDate};

pub const COSTS_UPDATED_KEY: &str = "costs_updated";

const COSTS_MAX_AGE_MONTHS: u32 = 1;

const DATE_FORMAT: &str = "%Y-%m-%d";

pub fn parse_costs_updated(
    table: &toml::map::Map<String, toml::Value>,
) -> Result<Option<NaiveDate>, String> {
    let text = match table.get(COSTS_UPDATED_KEY) {
        None => return Ok(None),
        Some(toml::Value::Datetime(value)) => value.to_string(),
        Some(toml::Value::String(value)) => value.clone(),
        Some(_) => {
            return Err(format!(
                "{COSTS_UPDATED_KEY} must be a date like 2026-12-22"
            ));
        }
    };
    NaiveDate::parse_from_str(&text, DATE_FORMAT)
        .map(Some)
        .map_err(|_| format!("{COSTS_UPDATED_KEY} must be a date like 2026-12-22, got {text:?}"))
}

#[must_use]
pub fn costs_are_stale(updated: Option<NaiveDate>, today: NaiveDate) -> bool {
    updated.is_none_or(|date| {
        date.checked_add_months(Months::new(COSTS_MAX_AGE_MONTHS))
            .is_none_or(|due| today >= due)
    })
}

#[must_use]
pub fn format_costs_date(date: NaiveDate) -> String {
    date.format(DATE_FORMAT).to_string()
}

#[must_use]
pub fn local_today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

#[cfg(test)]
#[path = "cost_dates_tests.rs"]
mod tests;
