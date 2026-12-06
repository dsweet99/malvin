use std::path::{Path, PathBuf};

use crate::agent_process::AuthError;

const AGY_STATE_DIR: [&str; 2] = [".gemini", "antigravity-cli"];
const OAUTH_TOKEN_FILE: &str = "antigravity-oauth-token";
const API_KEY_ENV: &str = "GEMINI_API_KEY";
const ADC_ENV: &str = "AGY_ADC_AUTH";

pub fn ensure_agy_authenticated() -> Result<(), AuthError> {
    super::agy_cli::discover::resolve_agy_bin().map_err(AuthError)?;
    let token = agy_oauth_token_path();
    if agy_credentials_present(&token, &|key| std::env::var(key).ok()) {
        return Ok(());
    }
    Err(AuthError(format!(
        "Antigravity (agy:) backend is not authenticated. Run `agy` once and sign in with Google \
         (expected {}), set {ADC_ENV}=true for Application Default Credentials, or set \
         {API_KEY_ENV} with \"modelProvider\": \"gemini\" in ~/.gemini/antigravity-cli/settings.json.",
        token.display()
    )))
}

fn agy_oauth_token_path() -> PathBuf {
    let mut path = crate::workspace::user_home::user_home_dir();
    path.extend(AGY_STATE_DIR);
    path.join(OAUTH_TOKEN_FILE)
}

pub(crate) fn agy_credentials_present(
    token: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> bool {
    let set = |key: &str| env(key).is_some_and(|value| !value.trim().is_empty());
    let adc = env(ADC_ENV)
        .is_some_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1"));
    token.is_file() || adc || set(API_KEY_ENV)
}

#[cfg(test)]
mod tests {
    use super::agy_credentials_present;

    #[test]
    fn credentials_come_from_the_login_token_adc_or_an_api_key() {
        let tmp = tempfile::tempdir().expect("tmp");
        let token = tmp.path().join("antigravity-oauth-token");
        let none = |_: &str| None;
        assert!(!agy_credentials_present(&token, &none));
        let adc = |key: &str| (key == "AGY_ADC_AUTH").then(|| "TRUE".to_string());
        assert!(agy_credentials_present(&token, &adc));
        let adc_off = |key: &str| (key == "AGY_ADC_AUTH").then(|| "0".to_string());
        assert!(!agy_credentials_present(&token, &adc_off));
        let key = |key: &str| (key == "GEMINI_API_KEY").then(|| "k".to_string());
        assert!(agy_credentials_present(&token, &key));
        let blank = |key: &str| (key == "GEMINI_API_KEY").then(|| "  ".to_string());
        assert!(!agy_credentials_present(&token, &blank));
        std::fs::write(&token, "{}").expect("write");
        assert!(agy_credentials_present(&token, &none));
    }
}
