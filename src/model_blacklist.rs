use crate::sync_recover::MutexExt;
use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex};

use crate::config::model_id::ParsedModel;
use crate::config::model_list::ModelList;

pub const BLACKLIST_ENV: &str = "MALVIN_BLACKLISTED_MODELS";

static BLACKLIST: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(|| {
    let inherited = std::env::var(BLACKLIST_ENV).unwrap_or_default();
    Mutex::new(
        inherited
            .lines()
            .filter(|id| !id.is_empty())
            .map(crate::config::model_id::model_identity_key)
            .collect(),
    )
});

fn with_blacklist<T>(body: impl FnOnce(&mut BTreeSet<String>) -> T) -> T {
    body(&mut BLACKLIST.lock_recover())
}

#[must_use]
pub fn is_blacklisted(model: &ParsedModel) -> bool {
    with_blacklist(|ids| ids.contains(&model.identity_key()))
}

pub fn blacklist(model: &ParsedModel) {
    with_blacklist(|ids| ids.insert(model.identity_key()));
}

#[must_use]
pub fn all_blacklisted(models: &ModelList) -> bool {
    models.iter().all(is_blacklisted)
}

#[must_use]
pub fn all_blacklisted_error(models: &ModelList) -> String {
    format!(
        "ABORT: every model in `{}` is blacklisted for this run because its backend is not installed",
        models.cli_value()
    )
}

pub fn pass_to_worker(command: &mut std::process::Command) {
    let ids = with_blacklist(|ids| ids.iter().cloned().collect::<Vec<_>>().join("\n"));
    if !ids.is_empty() {
        command.env(BLACKLIST_ENV, ids);
    }
}

#[cfg(test)]
pub(crate) fn clear_for_test() {
    with_blacklist(BTreeSet::clear);
}

#[cfg(test)]
#[path = "model_blacklist_tests.rs"]
mod tests;
