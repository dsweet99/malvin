use crate::agent_process::{AuthError, credential_value};

pub(crate) const CURSOR_KEYS: &[&str] =
    &["CURSOR_API_KEY", "CURSOR_AGENT_API_KEY", "AGENT_API_KEY"];

#[must_use]
pub fn effective_sdk_api_key() -> Option<String> {
    CURSOR_KEYS.iter().find_map(|key| {
        let value = std::env::var(key).ok()?;
        credential_value(&value).map(str::to_owned)
    })
}

pub fn ensure_sdk_authenticated() -> Result<(), AuthError> {
    if effective_sdk_api_key().is_some() {
        return Ok(());
    }
    Err(AuthError(format!(
        "Cursor SDK backend is not authenticated. Set {}. `agent login` alone is not enough.",
        CURSOR_KEYS.join(" or ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_sdk_authenticated_ok_with_key() {
        let _guard = crate::test_support::test_utils::test_env_lock();
        crate::agent_process::with_env("CURSOR_API_KEY", Some("test-key"), || {
            assert!(ensure_sdk_authenticated().is_ok());
        });
    }
}
