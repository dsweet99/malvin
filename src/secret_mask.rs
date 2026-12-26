use serde_json::Value;

const SECRET_NAME_PARTS: [&str; 8] = [
    "API_KEY",
    "APIKEY",
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "CREDENTIAL",
    "PRIVATE_KEY",
];
const MIN_SECRET_CHARS: usize = 12;

struct Secret {
    text: String,
    replacement: String,
}

#[derive(Default)]
pub struct SecretMasker {
    longest_first: Vec<Secret>,
}

impl SecretMasker {
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_vars(std::env::vars_os().filter_map(|(name, value)| {
            Some((name.into_string().ok()?, value.into_string().ok()?))
        }))
    }

    pub fn from_vars(vars: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut longest_first: Vec<Secret> = vars
            .into_iter()
            .filter(|(name, value)| is_secret(name, value))
            .flat_map(|(name, value)| forms(&name, value))
            .collect();
        longest_first.sort_by_key(|secret| std::cmp::Reverse(secret.text.len()));
        Self { longest_first }
    }

    #[must_use]
    pub fn mask_text(&self, text: &str) -> String {
        let mut out = text.to_string();
        for secret in &self.longest_first {
            if out.contains(&secret.text) {
                out = out.replace(&secret.text, &secret.replacement);
            }
        }
        out
    }

    #[must_use]
    pub fn mask_value(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.mask_text(text)),
            Value::Array(items) => items.iter().map(|item| self.mask_value(item)).collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(key, item)| (self.mask_text(key), self.mask_value(item)))
                .collect(),
            other => other.clone(),
        }
    }
}

fn is_secret(name: &str, value: &str) -> bool {
    let name = name.to_ascii_uppercase();
    SECRET_NAME_PARTS.iter().any(|part| name.contains(part))
        && value.chars().count() >= MIN_SECRET_CHARS
        && !value.contains(char::is_whitespace)
}
fn forms(name: &str, value: String) -> Vec<Secret> {
    let quoted = Value::from(value.as_str()).to_string();
    let escaped = quoted[1..quoted.len() - 1].to_string();
    let mut texts = vec![value];
    if escaped != texts[0] {
        texts.push(escaped);
    }
    texts
        .into_iter()
        .map(|text| Secret {
            text,
            replacement: format!("[REDACTED:{name}]"),
        })
        .collect()
}

#[cfg(test)]
#[path = "secret_mask_tests.rs"]
mod secret_mask_tests;
