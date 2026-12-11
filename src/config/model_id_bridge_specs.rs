use super::model_id_spec::{BackendSpec, split_slug};
use super::{AGY_PREFIX, CLAUDE_PREFIX, ModelBackend, ParsedModel};
use crate::config::model_param::{agy_params, claude_params};

pub(super) struct ClaudeSpec;
pub(super) struct AgySpec;

impl BackendSpec for ClaudeSpec {
    fn prefix(&self) -> &'static str {
        CLAUDE_PREFIX
    }
    fn label(&self) -> &'static str {
        "claude"
    }
    fn drain_idle_prefix(&self) -> &'static str {
        "claude timed out"
    }
    fn wire_label(&self) -> &'static str {
        "claude"
    }
    fn wire_parse_label(&self) -> Option<&'static str> {
        Some("JSONL")
    }
    fn wire_model(&self, model: &ParsedModel) -> String {
        model.slug.clone()
    }
    fn parse_slug(&self, rest: &str) -> Result<ParsedModel, String> {
        let (slug, raw) = split_slug(rest)?;
        let params = claude_params(&slug, &raw)?;
        Ok(ParsedModel {
            backend: ModelBackend::Claude,
            slug,
            params,
        })
    }
}


impl BackendSpec for AgySpec {
    fn prefix(&self) -> &'static str {
        AGY_PREFIX
    }
    fn label(&self) -> &'static str {
        "agy"
    }
    fn drain_idle_prefix(&self) -> &'static str {
        "agy timed out"
    }
    fn wire_label(&self) -> &'static str {
        "agy"
    }
    fn wire_parse_label(&self) -> Option<&'static str> {
        Some("JSONL")
    }
    fn wire_model(&self, model: &ParsedModel) -> String {
        model.slug.clone()
    }
    fn parse_slug(&self, rest: &str) -> Result<ParsedModel, String> {
        let (slug, raw) = split_slug(rest)?;
        Ok(ParsedModel {
            backend: ModelBackend::Agy,
            params: agy_params(&slug, &raw)?,
            slug,
        })
    }
}
