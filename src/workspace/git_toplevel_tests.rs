use super::git_worktree_toplevel;
use crate::test_support::test_utils::{SavedEnvVars, git_init};

#[test]
fn answer_follows_nested_init_and_removal_of_dot_git() {
    let tmp = tempfile::tempdir().unwrap();
    let outer = tmp.path().canonicalize().unwrap();
    let inner = outer.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    assert_eq!(git_worktree_toplevel(&inner), None);
    git_init(&outer);
    assert_eq!(git_worktree_toplevel(&inner), Some(outer.clone()));
    assert_eq!(git_worktree_toplevel(&inner), Some(outer.clone()));
    git_init(&inner);
    assert_eq!(git_worktree_toplevel(&inner), Some(inner.clone()));
    std::fs::remove_dir_all(inner.join(".git")).unwrap();
    assert_eq!(git_worktree_toplevel(&inner), Some(outer.clone()));
    std::fs::remove_dir_all(outer.join(".git")).unwrap();
    assert_eq!(git_worktree_toplevel(&inner), None);
}

#[test]
fn directory_outside_git_does_not_launch_git() {
    use std::os::unix::fs::PermissionsExt;
    let _env_guard = crate::test_support::test_utils::test_env_lock();
    let _env = SavedEnvVars::capture(&["PATH", "GIT_DIR"]);
    let tmp = tempfile::tempdir().unwrap();
    let launched = tmp.path().join("launched");
    let fake_git = tmp.path().join("git");
    let script = format!("#!/bin/sh\n: > '{}'\n", launched.display());
    std::fs::write(&fake_git, script).unwrap();
    std::fs::set_permissions(&fake_git, std::fs::Permissions::from_mode(0o755)).unwrap();
    #[allow(unsafe_code)]
    unsafe {
        std::env::remove_var("GIT_DIR");
        std::env::set_var("PATH", tmp.path());
    }
    assert_eq!(git_worktree_toplevel(tmp.path()), None);
    assert!(!launched.exists());
}

#[test]
fn git_dir_variable_still_decides_outside_a_repository() {
    let _env_guard = crate::test_support::test_utils::test_env_lock();
    let _env = SavedEnvVars::capture(&["GIT_DIR", "GIT_WORK_TREE"]);
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let (repo, plain) = (root.join("repo"), root.join("plain"));
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&plain).unwrap();
    git_init(&repo);
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("GIT_DIR", repo.join(".git"));
        std::env::set_var("GIT_WORK_TREE", &plain);
    }
    assert_eq!(git_worktree_toplevel(&plain), Some(plain));
}
