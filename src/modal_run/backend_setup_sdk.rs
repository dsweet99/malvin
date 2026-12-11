use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::backend_setup_trait::ModalBackendSetup;
use crate::backends::claude_sdk::auth::{claude_keys, has_claude_login};
use crate::config::model_id::ParsedModel;

pub(super) struct ClaudeSetup;
pub(super) struct AgySetup;

impl ModalBackendSetup for ClaudeSetup {
    fn image_layer(&self, _home: &Path) -> Option<Vec<String>> {
        None
    }

    fn sandbox_env(&self) -> BTreeMap<String, String> {
        BTreeMap::from([("IS_SANDBOX".to_string(), "1".to_string())])
    }

    fn login_candidates(&self, home: &Path) -> Vec<PathBuf> {
        crate::backends::claude_sdk::auth::claude_login_candidates(home)
    }

    fn credential_preflight(&self, _model: &ParsedModel, home: &Path) -> Result<(), String> {
        if has_claude_login(home) {
            return Ok(());
        }
        Err(format!(
            "malvin --remote=modal:sandbox with a claude: model needs {} or a Claude Code login.",
            claude_keys().collect::<Vec<_>>().join(" or ")
        ))
    }
}

impl ModalBackendSetup for AgySetup {
    fn image_layer(&self, _home: &Path) -> Option<Vec<String>> {
        None
    }

    fn sandbox_env(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    fn login_candidates(&self, _home: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    fn credential_preflight(&self, model: &ParsedModel, _home: &Path) -> Result<(), String> {
        Err(format!(
            "malvin --remote=modal:sandbox does not support agy: models yet (got {model}); run it locally."
        ))
    }
}
