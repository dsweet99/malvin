use std::path::{Path, PathBuf};

use super::work_dir_for_path;

fn md_path_has_invalid_characters(s: &str) -> bool {
    if s.contains('\0') {
        return true;
    }
    #[cfg(windows)]
    if s.contains(['<', '>', ':', '"', '|', '?', '*']) {
        return true;
    }
    false
}

#[must_use]
#[allow(clippy::case_sensitive_file_extension_comparisons)]
pub fn looks_like_md_file_path_arg(arg: &str) -> bool {
    let trimmed = arg.trim();
    !trimmed.is_empty()
        && !trimmed.chars().any(char::is_whitespace)
        && trimmed.ends_with(".md")
        && !md_path_has_invalid_characters(trimmed)
}

fn md_path_is_within_cwd(cwd: &Path, path: &Path) -> bool {
    let Ok(cwd_canon) = cwd.canonicalize() else {
        return false;
    };
    let Ok(path_canon) = path.canonicalize() else {
        return false;
    };
    path_canon == cwd_canon || path_canon.starts_with(&cwd_canon)
}

enum MdRequestPath {
    Literal,
    File(PathBuf),
    Outside,
}

fn classify_md_request(arg: &str) -> MdRequestPath {
    if !looks_like_md_file_path_arg(arg) {
        return MdRequestPath::Literal;
    }
    let path = Path::new(arg.trim());
    let Ok(cwd) = std::env::current_dir() else {
        return MdRequestPath::Literal;
    };
    let resolved = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    if !resolved.is_file() {
        MdRequestPath::Literal
    } else if md_path_is_within_cwd(&cwd, &resolved) {
        MdRequestPath::File(resolved)
    } else {
        MdRequestPath::Outside
    }
}

#[must_use]
pub fn is_existing_md_file_path(arg: &str) -> Option<PathBuf> {
    match classify_md_request(arg) {
        MdRequestPath::File(path) => Some(path),
        MdRequestPath::Literal | MdRequestPath::Outside => None,
    }
}

#[must_use]
pub fn refused_md_request(arg: &str) -> Option<String> {
    matches!(classify_md_request(arg), MdRequestPath::Outside).then(|| {
        format!(
            "REQUEST `{}` is an existing .md file outside the current directory; malvin reads a .md REQUEST only from inside the directory it is run in. Run malvin from a directory that contains the file.",
            arg.trim()
        )
    })
}

pub fn resolve_user_md_request(arg: &str) -> Result<(String, PathBuf), String> {
    match classify_md_request(arg) {
        MdRequestPath::File(path) => {
            let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            Ok((text, work_dir_for_path(&path)))
        }
        MdRequestPath::Outside => Err(refused_md_request(arg).unwrap_or_default()),
        MdRequestPath::Literal => Ok((arg.trim().to_string(), PathBuf::from("."))),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        looks_like_md_file_path_arg, md_path_has_invalid_characters, refused_md_request,
        resolve_user_md_request,
    };

    #[test]
    fn looks_like_md_file_path_arg_rejects_null_and_space_but_allows_dot_components() {
        assert!(looks_like_md_file_path_arg("plan.md"));
        assert!(looks_like_md_file_path_arg("  nested/plan.md  "));
        assert!(!looks_like_md_file_path_arg(""));
        assert!(!looks_like_md_file_path_arg("plan.mdx"));
        assert!(!looks_like_md_file_path_arg("my plan.md"));
        assert!(
            !looks_like_md_file_path_arg("bad\0.md"),
            "NUL must not be treated as a path"
        );
        assert!(looks_like_md_file_path_arg("../escape.md"));
        assert!(looks_like_md_file_path_arg("./local.md"));
        assert!(md_path_has_invalid_characters("x\0y"));
        assert!(!md_path_has_invalid_characters("ok.md"));
    }

    #[test]
    fn resolve_user_md_request_rejects_symlink_outside_cwd() {
        #[cfg(unix)]
        {
            use super::is_existing_md_file_path;
            use std::os::unix::fs::symlink;
            let _guard = crate::test_support::test_utils::test_env_lock();
            let tmp = tempfile::tempdir().unwrap();
            let outside = tempfile::tempdir().unwrap();
            std::fs::write(outside.path().join("secret.md"), "stolen").unwrap();
            let old_cwd = std::env::current_dir().unwrap();
            std::env::set_current_dir(tmp.path()).unwrap();
            symlink(
                outside.path().join("secret.md"),
                tmp.path().join("steal.md"),
            )
            .unwrap();
            assert!(is_existing_md_file_path("steal.md").is_none());
            let err = resolve_user_md_request("steal.md").expect_err("refused, not literal");
            assert!(err.contains("outside the current directory"), "{err}");
            assert!(refused_md_request("steal.md").is_some());
            std::env::set_current_dir(old_cwd).unwrap();
        }
    }

    #[test]
    fn resolve_user_md_request_treats_nul_path_as_literal_text() {
        let raw = "bad\0.md";
        let (text, wd) = resolve_user_md_request(raw).expect("literal");
        assert_eq!(text, raw);
        assert_eq!(wd, std::path::PathBuf::from("."));
    }

    #[test]
    fn dot_components_inside_cwd_read_the_file_and_outside_files_are_refused() {
        let _guard = crate::test_support::test_utils::test_env_lock();
        let tmp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("sub")).unwrap();
        std::fs::write(tmp.path().join("a.md"), "FILE CONTENT").unwrap();
        std::fs::write(tmp.path().join("sub/s.md"), "SUB CONTENT").unwrap();
        std::fs::write(outside.path().join("o.md"), "OUTSIDE").unwrap();
        let old_cwd = std::env::current_dir().unwrap();
        std::env::set_current_dir(tmp.path()).unwrap();
        let canon = tmp.path().canonicalize().unwrap();
        for (arg, text, wd) in [
            ("./a.md", "FILE CONTENT", canon.clone()),
            ("sub/../a.md", "FILE CONTENT", canon.clone()),
            ("./sub/s.md", "SUB CONTENT", canon.join("sub")),
        ] {
            let (got, got_wd) = resolve_user_md_request(arg).expect(arg);
            assert_eq!((got.as_str(), got_wd), (text, wd), "{arg}");
        }
        let outside_md = outside.path().join("o.md").display().to_string();
        assert!(resolve_user_md_request(&outside_md).is_err());
        std::env::set_current_dir(tmp.path().join("sub")).unwrap();
        assert!(resolve_user_md_request("../a.md").is_err());
        assert_eq!(
            resolve_user_md_request("../missing.md").unwrap().0,
            "../missing.md"
        );
        std::env::set_current_dir(old_cwd).unwrap();
    }
}
