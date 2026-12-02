use std::collections::BTreeMap;
use std::path::Path;

use crate::local_llm::provider_metadata::all_provider_auth_env_keys;

use crate::agent_process::{credential_value, env_key_nonempty};
use crate::backends::{claude_sdk::auth::CLAUDE_CODE_TOKEN, cursor_sdk::auth::CURSOR_KEYS};

#[must_use]
pub fn forwarded_env(lookup: impl Fn(&str) -> Option<String>) -> BTreeMap<String, String> {
    CURSOR_KEYS
        .iter()
        .copied()
        .chain([CLAUDE_CODE_TOKEN])
        .chain(all_provider_auth_env_keys())
        .filter_map(|k| {
            let v = lookup(k)?;
            credential_value(&v).is_some().then(|| (k.to_string(), v))
        })
        .collect()
}

#[must_use]
pub fn modal_credentials_present(home: &Path) -> bool {
    (env_key_nonempty("MODAL_TOKEN_ID") && env_key_nonempty("MODAL_TOKEN_SECRET"))
        || home.join(".modal.toml").is_file()
}
