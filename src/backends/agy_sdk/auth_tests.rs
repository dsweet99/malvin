use super::auth::agy_credentials_present;

fn present(pairs: &[(&str, &str)]) -> bool {
    let owned: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    agy_credentials_present(&|key| {
        owned
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    })
}

#[test]
fn api_key_or_custom_endpoint_counts_as_credentials() {
    assert!(present(&[("GEMINI_API_KEY", "k")]));
    assert!(present(&[("GOOGLE_API_KEY", "k")]));
    assert!(present(&[("MALVIN_AGY_BASE_URL", "http://127.0.0.1:1")]));
}

#[test]
fn missing_or_blank_keys_are_not_credentials() {
    assert!(!present(&[]));
    assert!(!present(&[("GEMINI_API_KEY", "  ")]));
    assert!(!present(&[("GOOGLE_CLOUD_PROJECT", "p")]));
}

#[test]
fn vertex_needs_the_flag_and_a_project() {
    assert!(present(&[
        ("GOOGLE_GENAI_USE_VERTEXAI", "True"),
        ("GOOGLE_CLOUD_PROJECT", "p"),
    ]));
    assert!(present(&[
        ("GOOGLE_GENAI_USE_ENTERPRISE", "1"),
        ("GOOGLE_CLOUD_PROJECT", "p"),
    ]));
    assert!(!present(&[("GOOGLE_GENAI_USE_VERTEXAI", "true")]));
    assert!(!present(&[
        ("GOOGLE_GENAI_USE_VERTEXAI", "false"),
        ("GOOGLE_CLOUD_PROJECT", "p"),
    ]));
}

#[test]
fn not_authenticated_message_names_the_api_keys() {
    let message = super::auth::ensure_agy_authenticated()
        .err()
        .map(|e| e.0)
        .unwrap_or_default();
    assert!(message.is_empty() || message.contains("GEMINI_API_KEY"), "{message}");
}
