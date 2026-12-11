use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::model_id::ParsedModel;

pub trait ModalBackendSetup: Sync {
    fn image_layer(&self, home: &Path) -> Option<Vec<String>>;
    fn sandbox_env(&self) -> BTreeMap<String, String>;
    fn login_candidates(&self, home: &Path) -> Vec<PathBuf>;
    fn credential_preflight(&self, model: &ParsedModel, home: &Path) -> Result<(), String>;

    fn login_files(&self, home: &Path) -> Vec<PathBuf> {
        self.login_candidates(home)
            .into_iter()
            .filter(|p| p.is_file())
            .collect()
    }
}
