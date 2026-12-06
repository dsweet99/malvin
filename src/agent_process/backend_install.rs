pub const BACKEND_NOT_INSTALLED: &str = "backend not installed";

#[must_use]
pub fn backend_not_installed_message(backend: &str, detail: &str) -> String {
    format!("{backend} {BACKEND_NOT_INSTALLED}: {detail}")
}

#[must_use]
pub fn agent_string_is_backend_not_installed(message: &str) -> bool {
    message.contains(BACKEND_NOT_INSTALLED)
}

#[cfg(test)]
mod tests {
    use super::{agent_string_is_backend_not_installed, backend_not_installed_message};

    #[test]
    fn every_backend_install_failure_carries_the_marker() {
        for message in [
            crate::backends::codex_sdk::discover::CODEX_MISSING_HINT.to_string(),
            crate::backends::pi_backend::discover::NPM_PI_MISSING_HINT.to_string(),
            crate::backends::claude_sdk::bridge_install::install_failed_message("npm missing"),
            crate::backends::cursor_sdk::bridge_install::install_failed_message("npm missing"),
            crate::backends::agy_sdk::bridge_install::install_failed_message("python3 missing"),
            backend_not_installed_message("x", "y"),
        ] {
            assert!(agent_string_is_backend_not_installed(&message), "{message}");
            assert!(
                crate::agent_process::agent_text_is_non_retryable(&message),
                "{message}"
            );
        }
    }

    #[test]
    fn other_failures_are_not_install_failures() {
        for message in [
            "Insufficient funds",
            "Claude backend is not authenticated.",
            "MALVIN_CURSOR_SDK_BRIDGE is set but not a file: /nope",
            "cannot use this model",
        ] {
            assert!(!agent_string_is_backend_not_installed(message), "{message}");
        }
    }
}
