use std::path::PathBuf;
use std::sync::OnceLock;

use crate::venv_bridge_install::{VenvBridge, VenvBridgePackage};

macro_rules! payload_file {
    ($rel:literal) => {
        (
            $rel,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/bridges/agy-sdk-bridge/",
                $rel
            ))
            .as_slice(),
        )
    };
}

pub(crate) const PAYLOAD: &[(&str, &[u8])] = &[
    payload_file!("requirements.txt"),
    payload_file!("agy_bridge.py"),
    payload_file!("agy_step_map.py"),
    payload_file!("agy_list_models.py"),
];

pub(crate) const BRIDGE_SCRIPT: &str = "agy_bridge.py";
pub(crate) const LIST_MODELS_SCRIPT: &str = "agy_list_models.py";
const PYTHON_OVERRIDE_ENV: &str = "MALVIN_AGY_PYTHON";

const PACKAGE: VenvBridgePackage = VenvBridgePackage {
    dir_name: "agy-sdk-bridge",
    pip_label: "Google Antigravity SDK (google-antigravity)",
    payload: PAYLOAD,
};

#[must_use]
pub fn default_install_dir() -> PathBuf {
    PACKAGE.default_install_dir()
}

pub fn ensure_installed() -> Result<VenvBridge, String> {
    static CACHED: OnceLock<Result<VenvBridge, String>> = OnceLock::new();
    if let Some(python) = python_override() {
        return python.and_then(|python| payload_only(python, &default_install_dir()));
    }
    crate::venv_bridge_install::ensure_installed_cached(&PACKAGE, &CACHED)
        .map_err(|error| install_failed_message(&error))
}

fn python_override() -> Option<Result<PathBuf, String>> {
    crate::workspace::support_paths::env_path_override(
        PYTHON_OVERRIDE_ENV,
        crate::workspace::support_paths::OverrideKind::Executable,
        "it must be a Python with google-antigravity installed",
    )
}

pub(crate) fn payload_only(python: PathBuf, dir: &std::path::Path) -> Result<VenvBridge, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let _lock = crate::npm_bridge_install::lock_install_dir(dir)?;
    crate::npm_bridge_install::write_payload(PAYLOAD, dir)?;
    Ok(VenvBridge {
        python,
        dir: dir.to_path_buf(),
    })
}

pub fn install_into(dest: &std::path::Path) -> Result<VenvBridge, String> {
    PACKAGE.install_into(dest)
}

pub fn install_failed_message(reason: &str) -> String {
    crate::agent_process::backend_not_installed_message(
        "agy",
        &format!(
            "the Antigravity SDK bridge is missing and could not be installed: {reason}\nagy: models need Python >= 3.10 with venv and pip. Install them and retry (or set {PYTHON_OVERRIDE_ENV} to a Python that has google-antigravity)."
        ),
    )
}
