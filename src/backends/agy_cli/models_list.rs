use std::process::Command;
use std::time::Duration;

use crate::config::thinking_level::{ThinkingLevel, joined_level_names};

const LIST_TIMEOUT: Duration = Duration::from_mins(1);
const ERROR_CHARS: usize = 240;

pub fn list_agy_display_models() -> Result<Vec<(String, String)>, String> {
    let bin = super::agy_cli::discover::resolve_agy_bin()?;
    let mut cmd = Command::new(bin);
    cmd.arg("models").stdin(std::process::Stdio::null());
    let output = crate::command_output_timeout::command_output_with_timeout(
        cmd,
        LIST_TIMEOUT,
        "agy models",
    )?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "agy models failed: {}",
            err.trim().chars().take(ERROR_CHARS).collect::<String>()
        ));
    }
    let rows = parse_models(&String::from_utf8_lossy(&output.stdout));
    if rows.is_empty() {
        return Err("agy models returned no models".into());
    }
    Ok(rows)
}

struct ModelRow {
    slug: String,
    display: String,
    efforts: Vec<ThinkingLevel>,
}

pub(crate) fn parse_models(body: &str) -> Vec<(String, String)> {
    let mut rows: Vec<ModelRow> = Vec::new();
    for (slug, display) in body.lines().filter_map(|line| line.split_once('\t')) {
        let (slug, display) = (slug.trim(), display.trim());
        let Some((base, level)) = effort_suffix(slug) else {
            rows.push(ModelRow {
                slug: slug.to_string(),
                display: display.to_string(),
                efforts: Vec::new(),
            });
            continue;
        };
        if let Some(row) = rows.iter_mut().find(|row| row.slug == base) {
            row.efforts.push(level);
            continue;
        }
        rows.push(ModelRow {
            slug: base.to_string(),
            display: base_display(display),
            efforts: vec![level],
        });
    }
    rows.into_iter().map(display_row).collect()
}

fn effort_suffix(slug: &str) -> Option<(&str, ThinkingLevel)> {
    let (base, suffix) = slug.rsplit_once('-')?;
    ThinkingLevel::parse(suffix)
        .filter(|level| ThinkingLevel::AGY_EFFORT.contains(level))
        .map(|level| (base, level))
}

fn base_display(display: &str) -> String {
    display
        .rsplit_once(" (")
        .map_or(display, |(base, _)| base)
        .to_string()
}

fn display_row(mut row: ModelRow) -> (String, String) {
    if row.efforts.is_empty() {
        return (row.slug, row.display);
    }
    row.efforts.sort_by_key(|level| ThinkingLevel::ALL.iter().position(|l| l == level));
    let efforts = joined_level_names(&row.efforts);
    (row.slug, format!("{} effort={efforts}", row.display))
}
