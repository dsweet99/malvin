use std::path::{Path, PathBuf};

pub const HOME_AGENT_MD_FILENAME: &str = "AGENT.md";

#[must_use]
pub fn home_agent_md_path_in(malvin_home: &Path) -> PathBuf {
    malvin_home.join(HOME_AGENT_MD_FILENAME)
}

#[must_use]
pub fn format_home_agent_md() -> String {
    let heading = format!(
        "User `~/{}/{HOME_AGENT_MD_FILENAME}`",
        crate::MALVIN_USER_HOME_DIR
    );
    format_labeled_file(
        &home_agent_md_path_in(&crate::malvin_user_home_root()),
        &heading,
    )
}

#[must_use]
pub(crate) fn format_labeled_file(path: &Path, heading: &str) -> String {
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    let body = raw.trim();
    if body.is_empty() {
        return String::new();
    }
    format!("## {heading}\n\n{body}\n")
}

#[cfg(test)]
#[path = "home_agent_md_tests.rs"]
mod home_agent_md_tests;
