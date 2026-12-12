use super::malvin_config_values::warn_config_once;

pub const EXPERIMENTAL_TABLE: &str = "experimental";
pub const FACTS_KEY: &str = "facts";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExperimentalFeatures {
    pub facts: bool,
}

#[must_use]
pub fn parse_experimental_features(
    text: impl crate::config::config_toml::ConfigToml,
) -> ExperimentalFeatures {
    let Ok(value) = text.toml() else {
        return ExperimentalFeatures::default();
    };
    let Some(table) = value.get(EXPERIMENTAL_TABLE) else {
        return ExperimentalFeatures::default();
    };
    ExperimentalFeatures {
        facts: read_flag(table, FACTS_KEY),
    }
}

fn read_flag(table: &toml::Value, key: &str) -> bool {
    let Some(raw) = table.get(key) else {
        return false;
    };
    raw.as_bool().unwrap_or_else(|| {
        warn_config_once(&format!(
            "could not parse [{EXPERIMENTAL_TABLE}].{key}: must be a boolean"
        ));
        false
    })
}

#[cfg(test)]
mod tests {
    use super::{ExperimentalFeatures, parse_experimental_features};

    #[test]
    fn missing_table_or_key_means_off() {
        assert_eq!(
            parse_experimental_features(""),
            ExperimentalFeatures::default()
        );
        assert!(!parse_experimental_features("[experimental]\n").facts);
        assert!(!parse_experimental_features("facts = true\n").facts);
    }

    #[test]
    fn explicit_bool_is_honored() {
        assert!(parse_experimental_features("[experimental]\nfacts = true\n").facts);
        assert!(!parse_experimental_features("[experimental]\nfacts = false\n").facts);
    }

    #[test]
    fn non_bool_or_invalid_toml_means_off() {
        assert!(!parse_experimental_features("[experimental]\nfacts = \"yes\"\n").facts);
        assert!(!parse_experimental_features("[experimental\nfacts = true\n").facts);
    }

    #[test]
    fn hand_written_flag_survives_merge_with_bundled_template() {
        let mut on_disk =
            crate::config::config_toml::parse_toml_document("[experimental]\nfacts = true\n")
                .expect("toml");
        let template = crate::config::malvin_config_io::parse_template_value().expect("template");
        crate::config::malvin_config_io::merge_missing_keys(&mut on_disk, &template);
        let merged = toml::to_string(&on_disk).expect("serialize");
        assert!(parse_experimental_features(&merged).facts);
        assert!(
            crate::config::malvin_config_file::parse_malvin_config(&merged)
                .experimental
                .facts
        );
    }

    #[test]
    fn bundled_template_does_not_ship_the_experimental_table() {
        let template = crate::config::config_toml::parse_toml_document(
            crate::config::malvin_config_io::DEFAULT_MALVIN_CONFIG_TEMPLATE,
        )
        .expect("template");
        assert!(template.get(super::EXPERIMENTAL_TABLE).is_none());
    }
}
