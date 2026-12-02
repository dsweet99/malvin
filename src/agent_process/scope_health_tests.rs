use super::*;

#[test]
fn demotion_is_sticky_and_idempotent() {
    demote_scope_support("test");
    demote_scope_support("test again");
    assert!(scope_support_demoted());
}

#[test]
fn socket_probe_distinguishes_live_and_dead_sockets() {
    let tmp = tempfile::tempdir().expect("tmp");
    let path = tmp.path().join("private");
    assert!(!socket_answers(&path));
    let listener = std::os::unix::net::UnixListener::bind(&path).expect("bind");
    assert!(socket_answers(&path));
    drop(listener);
    assert!(!socket_answers(&path), "stale socket file must not answer");
    let _ = user_manager_answers();
    let _ = user_manager_socket();
}

#[test]
fn proc_stat_state_handles_parens_in_comm() {
    assert_eq!(proc_stat_state("42 (a) b) Z 1 2"), Some('Z'));
    assert_eq!(proc_stat_state("42 (node) S 1 2"), Some('S'));
    assert_eq!(proc_stat_state("garbage"), None);
}

#[test]
fn exited_and_zombie_pids_count_as_exited() {
    assert!(!pid_has_exited(std::process::id()));
    assert!(pid_has_exited(u32::MAX));
    let mut child = std::process::Command::new("true").spawn().expect("spawn");
    let pid = child.id();
    let start = std::time::Instant::now();
    while !pid_has_exited(pid) {
        assert!(start.elapsed().as_secs() < 3, "zombie not detected");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    child.wait().expect("reap");
}

#[test]
fn dead_user_manager_demotes_scopes_only_after_the_probe_confirms() {
    assert!(scope_manager_alive_with(
        || true,
        || panic!("probe must not run")
    ));
    assert!(scope_manager_alive_with(|| false, || Ok(())));
    assert!(!scope_manager_alive_with(
        || false,
        || Err("Connection refused".into())
    ));
    assert!(scope_support_demoted());
    assert!(!crate::agent_process::agent_scope::agent_cgroups_enabled());
    let _ = crate::agent_process::agent_scope::scope_manager_alive;
}
