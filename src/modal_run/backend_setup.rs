use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use super::backend_setup_trait::ModalBackendSetup;
use crate::config::model_id::{ModelBackend, ParsedModel, parse_model_id};

use super::backends::{PI_DIR, PI_ENTRY, PI_PACKAGE, local_codex_version, local_pi_version};
use super::credentials::modal_credentials_present;
use crate::backends::codex_sdk::auth::{CODEX_HOME, codex_home_override, codex_login_candidates};
use crate::backends::cursor_sdk::auth::CURSOR_KEYS;
use crate::local_llm::provider_metadata::{
    OPENAI_API_KEY, PI_CODING_AGENT_DIR, pi_agent_dir_override, pi_login_candidates,
};

struct CursorSetup;
struct PiSetup;
struct CodexSetup;

#[must_use]
pub const fn modal_backend_setup(backend: ModelBackend) -> &'static dyn ModalBackendSetup {
    match backend {
        ModelBackend::Cursor => &CursorSetup,
        ModelBackend::Pi => &PiSetup,
        ModelBackend::Codex => &CodexSetup,
        ModelBackend::Claude => &super::backend_setup_sdk::ClaudeSetup,
        ModelBackend::Agy => &super::backend_setup_sdk::AgySetup,
    }
}

pub fn setup_for(model: &str) -> Result<&'static dyn ModalBackendSetup, String> {
    parse_model_id(model).map(|m| modal_backend_setup(m.backend))
}

pub fn preflight(model: &str, home: &Path) -> Result<(), String> {
    if !modal_credentials_present(home) {
        return Err(
            "malvin --remote=modal:sandbox needs Modal credentials. Run `modal setup`, or set MODAL_TOKEN_ID and MODAL_TOKEN_SECRET."
                .to_string(),
        );
    }
    for raw in crate::config::model_list::split_model_list(model)? {
        let parsed = parse_model_id(raw)?;
        modal_backend_setup(parsed.backend).credential_preflight(&parsed, home)?;
    }
    Ok(())
}

impl ModalBackendSetup for CursorSetup {
    fn image_layer(&self, _home: &Path) -> Option<Vec<String>> {
        None
    }

    fn sandbox_env(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    fn login_candidates(&self, _home: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    fn credential_preflight(&self, _model: &ParsedModel, _home: &Path) -> Result<(), String> {
        if crate::backends::cursor_sdk::effective_sdk_api_key().is_some() {
            return Ok(());
        }
        Err(format!(
            "malvin --remote=modal:sandbox with a cursor: model needs {}; `agent login` does not reach the Sandbox.",
            CURSOR_KEYS.join(" or "),
        ))
    }
}

impl ModalBackendSetup for PiSetup {
    fn image_layer(&self, home: &Path) -> Option<Vec<String>> {
        Some(vec![format!(
            "RUN mkdir -p {PI_DIR} && cd {PI_DIR} && npm install --no-audit --no-fund {PI_PACKAGE}@{}",
            local_pi_version(home)
        )])
    }

    fn sandbox_env(&self) -> BTreeMap<String, String> {
        let mut env = BTreeMap::from([("MALVIN_PI".to_string(), PI_ENTRY.to_string())]);
        env.extend(dir_override_env(
            PI_CODING_AGENT_DIR,
            pi_agent_dir_override(),
        ));
        env
    }

    fn login_candidates(&self, home: &Path) -> Vec<PathBuf> {
        pi_login_candidates(home)
    }

    fn credential_preflight(&self, model: &ParsedModel, _home: &Path) -> Result<(), String> {
        let Some((provider, _)) = model.pi_provider_and_model() else {
            return Ok(());
        };
        crate::backends::pi_backend::provider_auth_problem(provider).map_or(Ok(()), |problem| {
            Err(format!(
                "malvin --remote=modal:sandbox with {model} cannot start: {problem}"
            ))
        })
    }
}

impl ModalBackendSetup for CodexSetup {
    fn image_layer(&self, _home: &Path) -> Option<Vec<String>> {
        Some(vec![format!(
            "RUN npm install -g --no-audit --no-fund @openai/codex@{}",
            local_codex_version()
        )])
    }

    fn sandbox_env(&self) -> BTreeMap<String, String> {
        dir_override_env(CODEX_HOME, codex_home_override())
    }

    fn login_candidates(&self, home: &Path) -> Vec<PathBuf> {
        codex_login_candidates(home)
    }

    fn credential_preflight(&self, _model: &ParsedModel, home: &Path) -> Result<(), String> {
        if crate::agent_process::env_key_nonempty(OPENAI_API_KEY)
            || !self.login_files(home).is_empty()
        {
            return Ok(());
        }
        let candidates = self
            .login_candidates(home)
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(" or ");
        Err(format!(
            "malvin --remote=modal:sandbox with a codex: model needs {OPENAI_API_KEY} or {candidates}."
        ))
    }
}

fn dir_override_env(key: &str, dir: Option<PathBuf>) -> BTreeMap<String, String> {
    dir.map(|d| (key.to_string(), d.display().to_string()))
        .into_iter()
        .collect()
}

pub fn setups_for(models: &str) -> Result<Vec<&'static dyn ModalBackendSetup>, String> {
    let mut backends = Vec::new();
    let mut setups = Vec::new();
    for model in crate::config::model_list::split_model_list(models)? {
        let backend = parse_model_id(model)?.backend;
        if !backends.contains(&backend) {
            backends.push(backend);
            setups.push(setup_for(model)?);
        }
    }
    Ok(setups)
}

pub fn login_files_for(models: &str, home: &Path) -> Result<Vec<PathBuf>, String> {
    Ok(setups_for(models)?
        .iter()
        .flat_map(|setup| setup.login_files(home))
        .collect())
}
