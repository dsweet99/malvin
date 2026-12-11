use std::time::{Duration, Instant};

use crate::agent_process::child_health::*;

fn health_snapshot(t0: Instant, cpu: u64, threads: u32, ctxt: Option<u64>) -> ChildHealth {
    ChildHealth {
        state: ProcState::Live,
        counters_trusted: true,
        cpu_time_total: cpu,
        thread_count: Some(threads),
        voluntary_ctxt: ctxt,
        sample_time: t0,
    }
}
#[test]
fn health_progress_sees_cpu_or_ctxt_changes_and_silence_grace_clamps() {
    {
        let t0 = Instant::now();
        assert!(health_indicates_progress(
            &health_snapshot(t0, 10, 3, Some(100)),
            &health_snapshot(t0, 11, 3, Some(100)),
        ));
        assert!(health_indicates_progress(
            &health_snapshot(t0, 5, 1, Some(10)),
            &health_snapshot(t0, 5, 1, Some(11)),
        ));
    }
    {
        assert_eq!(
            silence_grace_for_rpc_timeout(Duration::from_secs(0)),
            Duration::from_millis(50)
        );
        assert_eq!(
            silence_grace_for_rpc_timeout(Duration::from_secs(100)),
            Duration::from_millis(250)
        );
    }
}
#[test]
fn cannot_sample_is_not_treated_as_absent_process_and_evaluate_maps_cannot_sample_pair_to_hung_not_not_running()
 {
    {
        assert_eq!(ChildHealth::cannot_sample().state, ProcState::Unknown);
        assert!(!ChildHealth::cannot_sample().state.has_exited());
        assert!(ChildHealth::process_absent().state.has_exited());
    }
    {
        let first = ChildHealth::cannot_sample();
        let second = ChildHealth::cannot_sample();
        assert_eq!(
            super::silence_outcome_from_pair(&first, &second),
            SilenceHealthOutcome::AppearsHung
        );
    }
}

#[test]
fn first_untrusted_second_trusted_does_not_infer_progress() {
    let t0 = Instant::now();
    let first = ChildHealth::cannot_sample();
    let second = health_snapshot(t0, 42, 1, Some(10_000));
    assert!(!health_indicates_progress(&first, &second));
    assert_eq!(
        super::silence_outcome_from_pair(&first, &second),
        SilenceHealthOutcome::AppearsHung
    );
}

#[test]
fn first_untrusted_second_trusted_zero_counters_still_no_progress() {
    let t0 = Instant::now();
    let first = ChildHealth::cannot_sample();
    let second = ChildHealth {
        state: ProcState::Live,
        counters_trusted: true,
        cpu_time_total: 0,
        thread_count: None,
        voluntary_ctxt: None,
        sample_time: t0,
    };
    assert!(!health_indicates_progress(&first, &second));
    assert_eq!(
        super::silence_outcome_from_pair(&first, &second),
        SilenceHealthOutcome::AppearsHung
    );
}

#[test]
fn silence_second_sample_io_failure_must_not_masquerade_as_progress() {
    let t0 = Instant::now();
    let first = health_snapshot(t0, 1000, 1, Some(99));
    let second = ChildHealth::cannot_sample();
    assert_eq!(
        super::silence_outcome_from_pair(&first, &second),
        SilenceHealthOutcome::AppearsHung,
        "failed second OS sample must not be treated as busy child via fake counter delta"
    );
}

#[test]
fn every_exited_proc_state_char_ends_the_silence_wait() {
    let t0 = Instant::now();
    let live = health_snapshot(t0, 1, 1, Some(1));
    for state in ['Z', 'X', 'x'] {
        let ended = ChildHealth {
            state: ProcState::from_proc_state_char(state),
            ..health_snapshot(t0, 1, 1, Some(1))
        };
        assert!(ended.state.has_exited(), "{state}");
        assert_eq!(
            super::silence_outcome_from_pair(&live, &ended),
            SilenceHealthOutcome::ChildZombie,
            "{state}"
        );
    }
    for state in ['R', 'S', 'D', 'T'] {
        assert_eq!(
            ProcState::from_proc_state_char(state),
            ProcState::Live,
            "{state}"
        );
    }
}

#[cfg(target_os = "linux")]
mod linux_parse {
    use super::linux::{parse_proc_stat_line, parse_status_voluntary_ctxt};
    #[test]
    fn parses_proc_stat_with_parentheses_in_comm_and_voluntary_ctxt_parsed_from_status() {
        {
            let line = "12345 (fake (name)) S 1 1 1 0 0 0 0 0 0 0 40 50 0 0 0 0 3";
            let p = parse_proc_stat_line(line).expect("parse");
            assert_eq!(p.state, b'S');
            assert_eq!(p.utime, 40);
            assert_eq!(p.stime, 50);
            assert_eq!(p.num_threads, 3);
        }
        {
            let s = "Name:\tfoo\nvoluntary_ctxt_switches:\t4242\n";
            assert_eq!(parse_status_voluntary_ctxt(s), Some(4242));
        }
    }

    #[test]
    fn voluntary_ctxt_parses_when_value_has_trailing_cr() {
        let s = "voluntary_ctxt_switches:\t4242\r";
        assert_eq!(
            parse_status_voluntary_ctxt(s),
            Some(4242),
            "trailing \\r after the numeric value must not break u64 parse"
        );
    }
}

#[cfg(target_os = "linux")]
mod linux_sample {
    use super::linux::sample_child_health_linux;

    #[test]
    fn absent_pid_reports_not_exists() {
        let h = sample_child_health_linux(u32::MAX);
        assert_eq!(
            h.state,
            crate::agent_process::child_health::ProcState::Absent
        );
    }
}

#[cfg(target_os = "macos")]
mod macos_sample;
