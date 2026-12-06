use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::npm_bridge_install::{
    PayloadFiles, fnv1a64, lock_install_dir, sdk_bridge_dir, write_payload,
};

const REQUIREMENTS: &str = "requirements.txt";
const VENV_DIR: &str = ".venv";
const VENV_STAMP: &str = ".malvin-venv-stamp";
const PYTHON_ENV: &str = "MALVIN_PYTHON";
const SYSTEM_PYTHON: &str = "python3";

#[derive(Debug, Clone, Copy)]
pub struct VenvBridgePackage {
    pub dir_name: &'static str,
    pub pip_label: &'static str,
    pub payload: PayloadFiles,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenvBridge {
    pub python: PathBuf,
    pub dir: PathBuf,
}

impl VenvBridge {
    #[must_use]
    pub fn script(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

impl VenvBridgePackage {
    #[must_use]
    pub fn default_install_dir(&self) -> PathBuf {
        sdk_bridge_dir(self.dir_name)
    }

    pub fn install_into(&self, dest: &Path) -> Result<VenvBridge, String> {
        self.install_into_using(dest, &resolve_python)
    }

    pub(crate) fn install_into_using(
        &self,
        dest: &Path,
        python: &dyn Fn() -> Result<PathBuf, String>,
    ) -> Result<VenvBridge, String> {
        fs::create_dir_all(dest).map_err(|e| format!("mkdir {}: {e}", dest.display()))?;
        let _lock = lock_install_dir(dest)?;
        write_payload(self.payload, dest)?;
        if !self.deps_current(dest) {
            self.install_deps(dest, &python()?)?;
        }
        Ok(VenvBridge {
            python: venv_python(dest),
            dir: dest.to_path_buf(),
        })
    }

    pub(crate) fn deps_current(&self, dest: &Path) -> bool {
        venv_python(dest).is_file()
            && fs::read_to_string(dest.join(VENV_STAMP))
                .unwrap_or_default()
                .trim()
                == self.requirements_stamp()
    }

    fn install_deps(&self, dest: &Path, python: &Path) -> Result<(), String> {
        crate::output::print_stderr_line(
            crate::output::MALVIN_WHO,
            &format!(
                "installing {} into {} with pip…",
                self.pip_label,
                dest.display()
            ),
        );
        let venv = dest.join(VENV_DIR);
        run_step(Command::new(python).args(["-m", "venv"]).arg(&venv), dest)?;
        let pip_args = ["-m", "pip", "install", "--quiet", "--disable-pip-version-check"];
        run_step(
            Command::new(venv_python(dest))
                .args(pip_args)
                .arg("-r")
                .arg(dest.join(REQUIREMENTS)),
            dest,
        )?;
        let stamp = dest.join(VENV_STAMP);
        fs::write(&stamp, format!("{}\n", self.requirements_stamp()))
            .map_err(|e| format!("write {}: {e}", stamp.display()))
    }

    fn requirements_stamp(&self) -> String {
        let requirements = self
            .payload
            .iter()
            .find(|(rel, _)| *rel == REQUIREMENTS)
            .map_or(&[][..], |(_, bytes)| *bytes);
        format!("{:x}", fnv1a64(requirements))
    }
}

#[must_use]
pub fn venv_python(dest: &Path) -> PathBuf {
    dest.join(VENV_DIR).join("bin").join("python")
}

pub fn ensure_installed_cached(
    package: &VenvBridgePackage,
    cache: &OnceLock<Result<VenvBridge, String>>,
) -> Result<VenvBridge, String> {
    cache
        .get_or_init(|| package.install_into(&package.default_install_dir()))
        .clone()
}

fn resolve_python() -> Result<PathBuf, String> {
    if let Some(result) = crate::workspace::support_paths::env_path_override(
        PYTHON_ENV,
        crate::workspace::support_paths::OverrideKind::Executable,
        "",
    ) {
        return result;
    }
    crate::workspace::support_paths::lookup_bin_on_path(SYSTEM_PYTHON)
        .ok_or_else(|| format!("{SYSTEM_PYTHON} not found on PATH (set {PYTHON_ENV})"))
}

fn run_step(cmd: &mut Command, dest: &Path) -> Result<(), String> {
    cmd.current_dir(dest).stdin(Stdio::null());
    crate::backends::cursor_sdk::bridge_install_npm::attach_npm_stdio(cmd);
    let status = cmd
        .status()
        .map_err(|e| format!("failed to run {}: {e}", cmd.get_program().display()))?;
    if status.success() {
        return Ok(());
    }
    Err(format!(
        "`{} {}` failed in {} ({status}); check Python >= 3.10 and network access to PyPI",
        cmd.get_program().display(),
        cmd.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" "),
        dest.display()
    ))
}

#[cfg(test)]
#[path = "venv_bridge_install_tests.rs"]
mod tests;
