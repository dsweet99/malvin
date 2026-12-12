use std::borrow::Cow;

pub(crate) fn parse_toml_document(text: &str) -> Result<toml::Value, toml::de::Error> {
    toml::from_str::<toml::Table>(text).map(toml::Value::Table)
}

pub trait ConfigToml {
    fn toml(&self) -> Result<Cow<'_, toml::Value>, String>;
}

impl ConfigToml for &str {
    fn toml(&self) -> Result<Cow<'_, toml::Value>, String> {
        parse_toml_document(self)
            .map(Cow::Owned)
            .map_err(|e| format!("invalid TOML: {e}"))
    }
}

impl ConfigToml for &toml::Value {
    fn toml(&self) -> Result<Cow<'_, toml::Value>, String> {
        Ok(Cow::Borrowed(*self))
    }
}

impl ConfigToml for &String {
    fn toml(&self) -> Result<Cow<'_, toml::Value>, String> {
        self.as_str().toml().map(|v| Cow::Owned(v.into_owned()))
    }
}

impl ConfigToml for &&str {
    fn toml(&self) -> Result<Cow<'_, toml::Value>, String> {
        (**self).toml().map(|v| Cow::Owned(v.into_owned()))
    }
}
