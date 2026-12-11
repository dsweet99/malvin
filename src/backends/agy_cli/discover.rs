use std::path::PathBuf;

use crate::workspace::support_paths::{OverrideKind, env_path_override, lookup_bin_on_path};

pub const AGY_BIN_ENV: &str = "MALVIN_AGY";
const AGY_BIN: &str = "agy";
const INSTALLER_BIN_DIR: [&str; 2] = [".local", "bin"];
pub const AGY_MISSING_HINT: &str = "agy backend not installed: malvin needs the Google Antigravity CLI \
(`agy`) on PATH, in ~/.local/bin, or at MALVIN_AGY. Install it with \
`curl -fsSL https://antigravity.google/cli/install.sh | bash`.";

pub fn resolve_agy_bin() -> Result<PathBuf, String> {
    if let Some(result) = env_path_override(AGY_BIN_ENV, OverrideKind::Executable, AGY_MISSING_HINT)
    {
        return result;
    }
    lookup_bin_on_path(AGY_BIN)
        .or_else(installer_bin)
        .ok_or_else(|| AGY_MISSING_HINT.to_string())
}

fn installer_bin() -> Option<PathBuf> {
    let mut path = crate::workspace::user_home::user_home_dir();
    path.extend(INSTALLER_BIN_DIR);
    let candidate = path.join(AGY_BIN);
    crate::workspace::support_paths::is_executable_file(&candidate).then_some(candidate)
}
