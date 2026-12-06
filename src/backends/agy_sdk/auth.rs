use crate::agent_process::AuthError;

pub(crate) const AGY_API_KEYS: [&str; 2] = ["GEMINI_API_KEY", "GOOGLE_API_KEY"];
pub(crate) const AGY_BASE_URL_ENV: &str = "MALVIN_AGY_BASE_URL";
const VERTEX_FLAGS: [&str; 2] = ["GOOGLE_GENAI_USE_VERTEXAI", "GOOGLE_GENAI_USE_ENTERPRISE"];
const VERTEX_PROJECT: &str = "GOOGLE_CLOUD_PROJECT";

pub fn ensure_agy_authenticated() -> Result<(), AuthError> {
    if agy_credentials_present(&|key| std::env::var(key).ok()) {
        return Ok(());
    }
    Err(AuthError(format!(
        "Antigravity (agy:) backend is not authenticated. Set {}, or use Vertex AI with \
         GOOGLE_GENAI_USE_VERTEXAI=true and {VERTEX_PROJECT}. The Antigravity SDK does not use \
         the `agy` CLI's Google sign-in.",
        AGY_API_KEYS.join(" or "),
    )))
}

pub(crate) fn agy_credentials_present(env: &dyn Fn(&str) -> Option<String>) -> bool {
    let set = |key: &str| env(key).is_some_and(|value| !value.trim().is_empty());
    let vertex = VERTEX_FLAGS.iter().any(|flag| {
        env(flag).is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "true" | "1"))
    });
    AGY_API_KEYS.iter().any(|key| set(key))
        || set(AGY_BASE_URL_ENV)
        || (vertex && set(VERTEX_PROJECT))
}
