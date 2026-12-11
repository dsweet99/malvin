use std::path::{Path, PathBuf};

use crate::agent_process::AuthError;

pub(crate) const CLAUDE_CODE_TOKEN: &str = "CLAUDE_CODE_OAUTH_TOKEN";

pub(crate) fn claude_keys() -> impl Iterator<Item = &'static str> {
    crate::local_llm::provider_metadata::ANTHROPIC_ENV_KEYS
        .iter()
        .copied()
        .chain([CLAUDE_CODE_TOKEN])
}

pub fn ensure_claude_authenticated() -> Result<(), AuthError> {
    if has_claude_login(&crate::workspace::user_home::user_home_dir()) {
        return Ok(());
    }
    Err(AuthError(format!(
        "Claude backend is not authenticated. Set {}; alternatively, run `claude login`.",
        claude_keys().collect::<Vec<_>>().join(" or "),
    )))
}

pub(crate) fn has_claude_login(home: &Path) -> bool {
    claude_keys().any(crate::agent_process::env_key_nonempty)
        || claude_login_candidates(home)
            .iter()
            .any(|path| path.is_file())
}

pub(crate) fn claude_login_candidates(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".claude.json"),
        home.join(".claude/.credentials.json"),
    ]
}
