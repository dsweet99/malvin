use std::sync::{Arc, Barrier};

use super::*;

const DEAD: u32 = 999_999_999;

fn alive_unless_dead(pid: u32) -> bool {
    pid != DEAD
}

#[test]
fn stale_reclaim_admits_exactly_one_of_many_concurrent_contenders() {
    for _ in 0..50 {
        let tmp = tempfile::tempdir().expect("tmp");
        let lock = tmp.path().join("x.lock");
        std::fs::write(&lock, format!("{DEAD}\n")).expect("stale");
        let barrier = Arc::new(Barrier::new(4));
        let handles: Vec<_> = (0..4_u32)
            .map(|i| {
                let (lock, barrier) = (lock.clone(), Arc::clone(&barrier));
                std::thread::spawn(move || {
                    barrier.wait();
                    try_acquire_as(&lock, 1000 + i, alive_unless_dead).expect("acquire")
                })
            })
            .collect();
        let results: Vec<Acquire> = handles
            .into_iter()
            .map(|h| h.join().expect("join"))
            .collect();
        let winners = results.iter().filter(|r| **r == Acquire::Acquired).count();
        assert_eq!(winners, 1, "{results:?}");
        let holder = read_lock_state(&lock).holder().expect("holder");
        assert!(
            results
                .iter()
                .all(|r| *r == Acquire::Acquired || *r == Acquire::HeldBy(holder))
        );
    }
}

#[test]
fn invalid_and_dead_locks_are_reclaimed_live_ones_are_not() {
    let tmp = tempfile::tempdir().expect("tmp");
    let lock = tmp.path().join("y.lock");
    for stale in ["", "garbage", &format!("{DEAD}")] {
        std::fs::write(&lock, stale).expect("write");
        assert_eq!(
            try_acquire_as(&lock, 7, alive_unless_dead),
            Ok(Acquire::Acquired)
        );
        std::fs::remove_file(&lock).expect("rm");
    }
    std::fs::create_dir_all(&lock).expect("dir in the way");
    assert_eq!(
        try_acquire_as(&lock, 7, alive_unless_dead),
        Ok(Acquire::Acquired)
    );
    assert_eq!(
        try_acquire_as(&lock, 8, alive_unless_dead),
        Ok(Acquire::HeldBy(7))
    );
    assert_eq!(
        try_acquire_as(&lock, 7, alive_unless_dead),
        Ok(Acquire::HeldBy(7))
    );
}

#[test]
fn release_removes_only_the_callers_lock() {
    let tmp = tempfile::tempdir().expect("tmp");
    let lock = tmp.path().join("z.lock");
    assert_eq!(try_acquire(&lock), Ok(Acquire::Acquired));
    release_if_held_by(&lock, std::process::id() + 1);
    assert!(lock.is_file());
    assert_eq!(live_holder(&lock), Some(std::process::id()));
    release_if_held_by(&lock, std::process::id());
    assert_eq!(read_lock_state(&lock), LockState::Missing);
    assert_eq!(parse_holder_pid(" 12 \n"), Some(12));
    assert_eq!(parse_holder_pid("12 34"), None);
}
