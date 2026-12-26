use super::{SecretMasker, forms, is_secret};
use serde_json::json;

const KEY: &str = "sk-test-0123456789abcdef";

fn masker(vars: &[(&str, &str)]) -> SecretMasker {
    SecretMasker::from_vars(
        vars.iter()
            .map(|(name, value)| ((*name).to_string(), (*value).to_string())),
    )
}

#[test]
fn only_long_unbroken_values_of_secret_named_variables_are_secrets() {
    for name in [
        "OPENAI_API_KEY",
        "openai_apikey",
        "GH_TOKEN",
        "DB_PASSWORD",
        "X_PASSWD",
        "MY_SECRET",
        "AWS_CREDENTIAL",
        "SSH_PRIVATE_KEY",
    ] {
        assert!(is_secret(name, KEY), "{name}");
    }
    assert!(!is_secret("HOME", KEY));
    assert!(is_secret("A_TOKEN", "123456789012"));
    assert!(!is_secret("A_TOKEN", "12345678901"));
    assert!(!is_secret("A_TOKEN", "two words and more"));
}

#[test]
fn masks_every_occurrence_in_nested_values_and_keys() {
    let masker = masker(&[("GH_TOKEN", KEY)]);
    let value =
        json!({"command": format!("a {KEY} b {KEY}"), "n": 3, "list": [KEY, null, true], KEY: 1});
    assert_eq!(
        masker.mask_value(&value),
        json!({
            "command": "a [REDACTED:GH_TOKEN] b [REDACTED:GH_TOKEN]",
            "n": 3,
            "list": ["[REDACTED:GH_TOKEN]", null, true],
            "[REDACTED:GH_TOKEN]": 1
        })
    );
}

#[test]
fn a_secret_that_contains_another_is_replaced_whole() {
    let masker = masker(&[
        ("A_TOKEN", "abcdefghijklmnop"),
        ("B_TOKEN", "abcdefghijklmnop-and-more"),
    ]);
    assert_eq!(
        masker.mask_text("x abcdefghijklmnop-and-more y abcdefghijklmnop"),
        "x [REDACTED:B_TOKEN] y [REDACTED:A_TOKEN]"
    );
}

#[test]
fn masks_a_secret_that_a_tool_printed_as_escaped_json() {
    let secret = r#"pa"ss\word-123456"#;
    let masker = masker(&[("DB_PASSWORD", secret)]);
    let printed = json!({ "p": secret }).to_string();
    assert_eq!(
        masker.mask_text(&printed),
        r#"{"p":"[REDACTED:DB_PASSWORD]"}"#
    );
    assert_eq!(masker.mask_text(secret), "[REDACTED:DB_PASSWORD]");
    assert_eq!(forms("A", KEY.into()).len(), 1);
}

#[test]
fn text_without_secrets_is_unchanged() {
    assert_eq!(SecretMasker::default().mask_text(KEY), KEY);
    let _ = SecretMasker::from_env();
}
