use std::path::PathBuf;

pub const NPM_PI_MISSING_HINT: &str = "pi backend not installed: malvin needs the TypeScript/npm Pi agent \
(@earendil-works/pi-coding-agent). Set MALVIN_PI to its cli.js or rpc-entry.js, or install the package.";

fn pi_override() -> Option<Result<PathBuf, String>> {
    crate::workspace::support_paths::env_path_override(
        "MALVIN_PI",
        crate::workspace::support_paths::OverrideKind::File,
        NPM_PI_MISSING_HINT,
    )
}

pub fn resolve_npm_pi_entry() -> Result<PathBuf, String> {
    if let Some(result) = pi_override() {
        return result;
    }
    first_entry_candidate().ok_or_else(|| NPM_PI_MISSING_HINT.to_string())
}

pub fn resolve_npm_pi_cli_entry() -> Result<PathBuf, String> {
    if let Some(result) = pi_override() {
        let path = result?;
        if path.file_name().is_some_and(|n| n == "cli.js") {
            return Ok(path);
        }
        if let Some(sibling) = sibling_cli_candidate(&path) {
            return Ok(sibling);
        }
        return Ok(path);
    }
    first_cli_entry_candidate().ok_or_else(|| NPM_PI_MISSING_HINT.to_string())
}

fn sibling_cli_candidate(path: &std::path::Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    [parent.join("cli.js"), parent.join("bundle/cli.js")]
        .into_iter()
        .find(|candidate| candidate.is_file())
}

fn first_cli_entry_candidate() -> Option<PathBuf> {
    for root in candidate_package_roots() {
        for rel in [
            "dist/bundle/cli.js",
            "dist/cli.js",
            "dist/bundle/rpc-entry.js",
            "dist/rpc-entry.js",
        ] {
            let candidate = root.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn first_entry_candidate() -> Option<PathBuf> {
    for root in candidate_package_roots() {
        for rel in [
            "dist/bundle/rpc-entry.js",
            "dist/rpc-entry.js",
            "dist/bundle/cli.js",
            "dist/cli.js",
        ] {
            let candidate = root.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn candidate_package_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    push_scoped(&mut roots, PathBuf::from("node_modules"));
    let home = crate::workspace::user_home::user_home_dir();
    push_scoped(
        &mut roots,
        home.join(crate::MALVIN_USER_HOME_DIR)
            .join("sdk-bridges/node_modules"),
    );
    push_npx_cache(&mut roots, &home.join(".npm/_npx"));
    roots
}

fn push_scoped(out: &mut Vec<PathBuf>, modules: PathBuf) {
    for scope in ["@earendil-works", "@mariozechner"] {
        let pkg = modules.join(scope).join("pi-coding-agent");
        if pkg.is_dir() {
            out.push(pkg);
        }
    }
}

fn push_npx_cache(out: &mut Vec<PathBuf>, npx_root: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(npx_root) else {
        return;
    };
    for entry in entries.flatten().take(24) {
        push_scoped(out, entry.path().join("node_modules"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malvin_pi_missing_file_errors_and_hint_mentions_package() {
        {
            let _lock = crate::test_support::test_utils::test_env_lock();
            crate::agent_process::with_env("MALVIN_PI", Some("/no/such/pi-entry.js"), || {
                let err = resolve_npm_pi_entry().expect_err("missing");
                assert!(
                    err.contains("MALVIN_PI is set but not a file")
                        && err.contains(NPM_PI_MISSING_HINT)
                );
            });
        }
        {
            assert!(NPM_PI_MISSING_HINT.contains("@earendil-works/pi-coding-agent"));
        }
    }
}
