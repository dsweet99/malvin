use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, Command, Stdio};

use super::sandbox_still_alive;
use crate::agent_process::clear_session_spawn_affiliation;
use crate::agent_process::unix_process_group_kill_targets::{
    is_session_affiliated_pid, kill_targets_among, vetted_signal_targets,
};
use crate::agent_process::unix_process_group_ps::{ProcRow, list_proc_rows};

fn blocked_script(dir: &std::path::Path, name: &str) -> Child {
    use std::os::unix::process::CommandExt;
    let script = dir.join(name);
    std::fs::write(&script, "#!/bin/sh\nread line\n").expect("write script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    Command::new(&script)
        .stdin(Stdio::piped())
        .process_group(0)
        .spawn()
        .expect("spawn script")
}

fn reap(mut child: Child) {
    let _ = child.kill();
    child.wait().expect("reap script");
}

#[test]
fn liveness_check_records_agent_children_when_the_baseline_is_empty() {
    let _env_guard = crate::test_support::test_utils::test_env_lock();
    clear_session_spawn_affiliation();
    let dir = tempfile::tempdir().expect("tempdir");
    let agent = blocked_script(dir.path(), "agent");
    let pid = agent.id();
    let alive = sandbox_still_alive(Some(pid), &HashSet::new());
    let recorded = is_session_affiliated_pid(pid);
    reap(agent);
    let alive_after_exit = sandbox_still_alive(Some(pid), &HashSet::new());
    clear_session_spawn_affiliation();
    assert!(alive && recorded);
    assert!(!alive_after_exit);
}

#[test]
fn targets_are_the_group_and_its_descendants_in_the_given_rows() {
    let row = |pid, pgid, ppid| ProcRow { pid, pgid, ppid };
    let leader = u32::MAX - 10;
    let rows = [
        row(leader, leader, 1),
        row(leader + 1, leader, 1),
        row(leader + 2, leader + 2, leader + 1),
        row(leader + 3, leader + 3, 1),
    ];
    assert_eq!(
        kill_targets_among(&rows, Some(leader), None),
        HashSet::from([leader, leader + 1, leader + 2])
    );
}

#[test]
fn signal_targets_are_refused_when_they_include_malvin_or_a_parent() {
    let row = |pid, ppid| ProcRow {
        pid,
        pgid: pid,
        ppid,
    };
    let (login, shell, malvin, agent, unrelated) = (10, 20, 30, 40, 50);
    let rows = [
        row(1, 0),
        row(login, 1),
        row(shell, login),
        row(malvin, shell),
        row(agent, malvin),
        row(unrelated, 1),
    ];
    let vet =
        |targets: &[u32]| vetted_signal_targets(targets.iter().copied().collect(), &rows, malvin);
    for protected in [1, login, shell, malvin] {
        assert_eq!(vet(&[agent, protected]), None, "pid {protected}");
    }
    assert_eq!(vet(&[agent]), Some(HashSet::from([agent])));
    assert_eq!(vet(&[]), Some(HashSet::new()));
}

#[cfg(target_os = "linux")]
#[test]
fn process_name_cut_inside_a_character_is_still_listed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let agent = blocked_script(dir.path(), "\u{e9}".repeat(12).as_str());
    let pid = agent.id();
    let comm = std::fs::read(format!("/proc/{pid}/comm")).expect("comm");
    let listed = list_proc_rows()
        .expect("rows")
        .iter()
        .any(|row| row.pid == pid && row.pgid == pid && row.ppid == std::process::id());
    reap(agent);
    assert!(std::str::from_utf8(&comm).is_err(), "fixture name is valid");
    assert!(listed);
}
