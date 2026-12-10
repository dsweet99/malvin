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

#[must_use]
pub fn model_fallback_reason(error: &str) -> Option<ModelFallbackReason> {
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
    fn agent_text_mentioning_restore_still_falls_back() {
        assert_eq!(
            model_fallback_reason("Insufficient funds; git restore: pathspec did not match"),
            Some(ModelFallbackReason::Account(AccountDenial::Funds))
        );
        assert_eq!(model_fallback_reason("cannot use this model"), None);
    }
}
