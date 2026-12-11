use super::*;
use std::time::Instant;

#[test]
fn attach_waits_for_the_agent_and_matches_units() {
    let dir = Path::new("/sys/fs/cgroup/u/app.slice/malvin-agent-1-0.scope");
    assert!(cgroup_dir_is_unit_scope(dir, "malvin-agent-1-0"));
    assert!(!cgroup_dir_is_unit_scope(dir, "malvin-agent-1-1"));
    assert!(wait_for_agent_cgroup(u32::MAX, &ScopeTarget::Unit("x".into())).is_none());
    assert!(attach_agent_scope(Some(ScopeTarget::Unit("malvin-agent-never".into())), None).is_ok());
    assert_eq!(without_stalling_runtime(|| 7), 7);
    let tmp = tempfile::tempdir().expect("tmp");
    let leaf = AgentCgroup::with_leaf(1, tmp.path().join("malvin-agent-1-0.scope"), false);
    sweep_stale_sibling_scopes(&leaf, &ScopeTarget::Unit("malvin-agent-1-0".into()));
    sweep_stale_sibling_scopes(&leaf, &ScopeTarget::Nested(tmp.path().to_path_buf()));
}

#[test]
fn leaf_and_root_cgroups_match_their_targets() {
    let scope = PathBuf::from("/sys/fs/cgroup/a/malvin-agent-1-0.scope");
    let unit = ScopeTarget::Unit("malvin-agent-1-0".into());
    let leaf = leaf_cgroup(5, &scope.join(LEAF_NAME), &unit).expect("leaf");
    assert_eq!(leaf.dir(), scope);
    assert!(leaf_cgroup(5, &scope, &unit).is_none());
    assert!(leaf_cgroup(5, &scope.join("other"), &unit).is_none());
    let nested = ScopeTarget::Nested(scope.join("malvin-nested-2-0"));
    let inner = leaf_cgroup(5, &scope.join("malvin-nested-2-0/agent"), &nested).expect("inner");
    assert_eq!(inner.dir(), scope.join("malvin-nested-2-0"));
    assert!(leaf_cgroup(5, &scope.join(LEAF_NAME), &nested).is_none());
    assert_eq!(
        root_cgroup(5, scope.clone(), &unit).map(|c| c.dir().to_path_buf()),
        Some(scope.clone())
    );
    assert!(root_cgroup(5, scope.join(LEAF_NAME), &unit).is_none());
    assert!(root_cgroup(5, scope, &nested).is_none());
}

fn exited_child() -> std::process::Child {
    let child = std::process::Command::new("true").spawn().expect("spawn");
    let start = Instant::now();
    while !pid_has_exited(child.id()) {
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "child did not exit"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    child
}

#[test]
fn dead_scope_wrapper_ends_the_wait_and_reports_the_real_failure() {
    let mut child = exited_child();
    let pid = child.id();
    let unit = ScopeTarget::Unit("malvin-agent-dead".into());
    let start = Instant::now();
    assert!(wait_for_agent_cgroup(pid, &unit).is_none());
    assert!(start.elapsed() < ATTACH_WAIT / 2, "waited on a zombie");
    let err = attach_agent_scope_with(Some(unit.clone()), Some(pid), |_| true).expect_err("dead");
    assert!(err.contains(SCOPE_WRAPPER_DIED), "{err}");
    assert!(attach_agent_scope_with(Some(unit), Some(pid), |_| false).is_ok());
    assert!(!scope_manager_gone(&ScopeTarget::Nested(PathBuf::from(
        "/nonexistent"
    ))));
    child.wait().expect("reap");
}
