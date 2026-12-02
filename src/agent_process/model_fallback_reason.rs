use super::billing::{AccountDenial, account_denial};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelFallbackReason {
    Account(AccountDenial),
    BackendNotInstalled,
}

impl ModelFallbackReason {
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Account(denial) => denial.reason(),
            Self::BackendNotInstalled => "a backend that is not installed",
        }
    }

    #[must_use]
    pub const fn blacklists_model(self) -> bool {
        matches!(self, Self::BackendNotInstalled)
    }
}

fn run_was_aborted(error: &str) -> bool {
    error.contains(" restore:")
        || error.starts_with("ABORT:")
        || error.contains("workspace session restore failed")
}

#[must_use]
pub fn model_fallback_reason(error: &str) -> Option<ModelFallbackReason> {
    if run_was_aborted(error) {
        return None;
    }
    if super::agent_string_is_backend_not_installed(error) {
        return Some(ModelFallbackReason::BackendNotInstalled);
    }
    account_denial(error).map(ModelFallbackReason::Account)
}

#[cfg(test)]
mod tests {
    use super::{AccountDenial, ModelFallbackReason, model_fallback_reason};

    #[test]
    fn install_failures_fall_back_and_blacklist() {
        let reason =
            model_fallback_reason(crate::backends::codex_sdk::discover::CODEX_MISSING_HINT);
        assert_eq!(reason, Some(ModelFallbackReason::BackendNotInstalled));
        assert!(reason.is_some_and(ModelFallbackReason::blacklists_model));
    }

    #[test]
    fn account_denials_fall_back_without_blacklisting() {
        let reason = model_fallback_reason("Insufficient funds");
        assert_eq!(
            reason,
            Some(ModelFallbackReason::Account(AccountDenial::Funds))
        );
        assert!(!reason.is_some_and(ModelFallbackReason::blacklists_model));
    }

    #[test]
    fn aborted_runs_and_other_failures_do_not_fall_back() {
        for error in [
            "ABORT: pi backend not installed: x",
            "pi backend not installed: x; workspace session restore failed",
            "cannot use this model",
        ] {
            assert_eq!(model_fallback_reason(error), None, "{error}");
        }
    }
}
