use std::path::Path;

use chrono::NaiveDate;

use crate::config::cost_dates::{COSTS_UPDATED_KEY, format_costs_date};

fn is_table_header(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with('[') && !trimmed.starts_with("[[")
}

fn header_rates_key(line: &str) -> Option<String> {
    let parsed: toml::Table = toml::from_str(line.trim()).ok()?;
    let (top, providers) = parsed.iter().next()?;
    let (provider, models) = providers.as_table()?.iter().next()?;
    let (model, body) = models.as_table()?.iter().next()?;
    let single = parsed.len() == 1 && providers.as_table()?.len() == 1;
    let leaf = models.as_table()?.len() == 1 && body.as_table().is_some_and(toml::Table::is_empty);
    (top == "agent" && single && leaf)
        .then(|| crate::config::malvin_config_file::rates_key(provider, model))
}

fn is_costs_updated_line(line: &str) -> bool {
    line.trim_start()
        .strip_prefix(COSTS_UPDATED_KEY)
        .is_some_and(|rest| rest.trim_start().starts_with('='))
}

fn matching_sections(lines: &[String], key: &str) -> Vec<(usize, usize)> {
    let headers: Vec<usize> = (0..lines.len())
        .filter(|&i| is_table_header(&lines[i]))
        .collect();
    headers
        .iter()
        .enumerate()
        .filter(|&(_, &at)| header_rates_key(&lines[at]).as_deref() == Some(key))
        .map(|(n, &at)| (at, headers.get(n + 1).copied().unwrap_or(lines.len())))
        .collect()
}

pub fn stamp_costs_updated_text(text: &str, key: &str, date: NaiveDate) -> Result<String, String> {
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let targets = matching_sections(&lines, key);
    if targets.is_empty() {
        return Err(format!("no [agent.*] cost table for {key}"));
    }
    let stamp = format!("{COSTS_UPDATED_KEY} = {}\n", format_costs_date(date));
    for &(header, end) in targets.iter().rev() {
        match (header + 1..end).find(|&i| is_costs_updated_line(&lines[i])) {
            Some(existing) => lines[existing].clone_from(&stamp),
            None => insert_after_header(&mut lines, header, &stamp),
        }
    }
    Ok(lines.concat())
}

fn insert_after_header(lines: &mut Vec<String>, header: usize, stamp: &str) {
    if !lines[header].ends_with('\n') {
        lines[header].push('\n');
    }
    lines.insert(header + 1, stamp.to_string());
}

fn verify_stamp(text: &str, key: &str, date: NaiveDate) -> Result<(), String> {
    let value = crate::config::config_toml::parse_toml_document(text)
        .map_err(|e| format!("stamped config is not valid TOML: {e}"))?;
    let parsed = crate::config::malvin_config_file::parse_model_token_cost_rates(&value)?;
    if parsed.updated.get(key) == Some(&date) {
        Ok(())
    } else {
        Err(format!(
            "stamped config does not record {COSTS_UPDATED_KEY} for {key}"
        ))
    }
}

pub fn write_costs_updated(path: &Path, key: &str, date: NaiveDate) -> Result<(), String> {
    if path == crate::workspace::workspace_paths::malvin_home_config_path() {
        crate::workspace::workspace_paths::assert_home_malvin_config_disk_io_allowed("write")?;
    }
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let stamped = stamp_costs_updated_text(&text, key, date)?;
    verify_stamp(&stamped, key, date)?;
    crate::atomic_file::replace_atomically(path, &stamped)
}

#[cfg(test)]
#[path = "cost_stamp_tests.rs"]
mod tests;
