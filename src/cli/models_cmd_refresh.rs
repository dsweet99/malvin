use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const MODELS_REFRESH_INTERVAL_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelsRefreshRecord {
    #[serde(default)]
    pub backends: BTreeMap<String, u64>,
}

type Refresher = fn() -> Result<(), String>;

const REFRESHERS: [(&str, Refresher); 4] = [
    ("pi", malvin::backends::pi_backend::refresh_npm_pi_models),
    (
        "claude",
        malvin::backends::claude_sdk::models_list::refresh_claude_models,
    ),
    ("codex", malvin::backends::codex_sdk::refresh_codex_models),
    (
        "agy",
        malvin::backends::agy_cli::models_list::refresh_agy_models,
    ),
];

#[must_use]
pub fn models_refresh_record_path() -> PathBuf {
    malvin::workspace::workspace_paths::malvin_user_home_root().join("last_models_refresh.json")
}

#[must_use]
pub fn load_refresh_record() -> ModelsRefreshRecord {
    std::fs::read_to_string(models_refresh_record_path())
        .ok()
        .and_then(|body| serde_json::from_str(&body).ok())
        .unwrap_or_default()
}

fn save_refresh_record(record: &ModelsRefreshRecord) -> Result<(), String> {
    crate::atomic_file::write_json_pretty(&models_refresh_record_path(), record)
}

#[cfg(test)]
#[must_use]
pub fn load_last_refresh_secs() -> Option<u64> {
    let record = load_refresh_record();
    REFRESHERS
        .iter()
        .map(|(name, _)| record.backends.get(*name).copied())
        .collect::<Option<Vec<u64>>>()?
        .into_iter()
        .min()
}

#[cfg(test)]
pub fn save_last_refresh_secs(now_secs: u64) -> Result<(), String> {
    let record = ModelsRefreshRecord {
        backends: REFRESHERS
            .iter()
            .map(|(name, _)| ((*name).to_string(), now_secs))
            .collect(),
    };
    save_refresh_record(&record)
}

fn backend_is_due(record: &ModelsRefreshRecord, name: &str, now_secs: u64) -> bool {
    record.backends.get(name).is_none_or(|&last| {
        !malvin::clock::age_is_within(last, now_secs, MODELS_REFRESH_INTERVAL_SECS)
    })
}

#[must_use]
pub fn models_refresh_is_due(now_secs: u64) -> bool {
    let record = load_refresh_record();
    REFRESHERS
        .iter()
        .any(|(name, _)| backend_is_due(&record, name, now_secs))
}

fn refresh_backends(
    record: &mut ModelsRefreshRecord,
    refreshers: &[(&str, Refresher)],
    now_secs: u64,
    force: bool,
) -> Vec<(String, String)> {
    let mut failures = Vec::new();
    for (name, refresh) in refreshers {
        if !force && !backend_is_due(record, name, now_secs) {
            continue;
        }
        match refresh() {
            Ok(()) => {
                record.backends.insert((*name).to_string(), now_secs);
            }
            Err(e) => failures.push(((*name).to_string(), e)),
        }
    }
    failures
}

pub fn perform_models_refresh(force: bool) {
    let now = malvin::clock::unix_now_secs();
    let mut record = load_refresh_record();
    let failures = refresh_backends(&mut record, &REFRESHERS, now, force);
    for (name, error) in failures {
        malvin::output::print_stdout_line(
            malvin::output::MALVIN_WHO,
            &format!("({name} model refresh failed: {error})"),
        );
    }
    if let Err(e) = save_refresh_record(&record) {
        malvin::output::print_stdout_line(
            malvin::output::MALVIN_WHO,
            &format!("(could not record model refresh time: {e})"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ok() -> Result<(), String> {
        Ok(())
    }

    fn fail() -> Result<(), String> {
        Err("boom".to_string())
    }

    #[test]
    fn failed_refresh_is_reported_and_stays_due() {
        let now = 1_000_000_u64;
        let mut record = ModelsRefreshRecord::default();
        let refreshers: [(&str, Refresher); 2] = [("good", ok), ("bad", fail)];
        let failures = refresh_backends(&mut record, &refreshers, now, false);
        assert_eq!(failures, vec![("bad".to_string(), "boom".to_string())]);
        assert_eq!(record.backends.get("good"), Some(&now));
        assert!(!backend_is_due(&record, "good", now));
        assert!(backend_is_due(&record, "bad", now));
        let later = now + 60;
        let failures = refresh_backends(&mut record, &[("good", fail)], later, false);
        assert!(
            failures.is_empty(),
            "fresh backend is skipped unless forced"
        );
        let failures = refresh_backends(&mut record, &[("good", fail)], later, true);
        assert_eq!(failures.len(), 1);
        assert_eq!(record.backends.get("good"), Some(&now));
    }

    #[test]
    fn old_single_timestamp_record_counts_as_never_refreshed() {
        let record: ModelsRefreshRecord =
            serde_json::from_str(r#"{"last_refresh_secs": 987654321}"#).expect("parse");
        assert!(record.backends.is_empty());
        assert!(backend_is_due(&record, "pi", 987_654_321));
    }

    #[test]
    fn models_refresh_due_check_logic() {
        let now = 1_000_000_u64;
        let recent = now - 3600;
        assert!(now.saturating_sub(recent) < MODELS_REFRESH_INTERVAL_SECS);
        let stale = now - (MODELS_REFRESH_INTERVAL_SECS + 10);
        assert!(now.saturating_sub(stale) >= MODELS_REFRESH_INTERVAL_SECS);
    }
}
