use super::{
    DO_DM_TEST_LOCK, StdoutMode, do_dm_stdout_markdown, do_dm_stdout_mode, enter_stdout_mode,
    heartbeat_stdout_suppressed, set_stdout_mode, stdout_mode,
};

fn lock() -> std::sync::MutexGuard<'static, ()> {
    DO_DM_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn each_mode_implies_its_checks() {
    let _lock = lock();
    let cases = [
        (StdoutMode::Normal, false, false, false),
        (StdoutMode::DmOnly { markdown: false }, true, false, true),
        (StdoutMode::DmOnly { markdown: true }, true, true, true),
        (StdoutMode::Silent, false, false, true),
    ];
    for (mode, dm, markdown, quiet_heartbeat) in cases {
        set_stdout_mode(mode);
        assert_eq!(stdout_mode(), mode);
        assert_eq!(do_dm_stdout_mode(), dm, "{mode:?}");
        assert_eq!(do_dm_stdout_markdown(), markdown, "{mode:?}");
        assert_eq!(heartbeat_stdout_suppressed(), quiet_heartbeat, "{mode:?}");
    }
    set_stdout_mode(StdoutMode::Normal);
}

#[test]
fn a_guard_restores_the_whole_previous_mode_including_markdown() {
    let _lock = lock();
    let markdown = StdoutMode::DmOnly { markdown: true };
    set_stdout_mode(markdown);
    {
        let _normal = enter_stdout_mode(StdoutMode::Normal);
        assert_eq!(stdout_mode(), StdoutMode::Normal);
        {
            let _silent = enter_stdout_mode(StdoutMode::Silent);
            assert_eq!(stdout_mode(), StdoutMode::Silent);
        }
        assert_eq!(stdout_mode(), StdoutMode::Normal);
    }
    assert_eq!(stdout_mode(), markdown);
    set_stdout_mode(StdoutMode::Normal);
}

#[test]
fn each_mode_shows_exactly_its_output_kinds() {
    use super::OutputKind::{DmBody, Display, Footnote, Heartbeat};
    let dm = StdoutMode::DmOnly { markdown: false };
    for kind in [Display, Heartbeat, DmBody, Footnote] {
        assert!(StdoutMode::Normal.shows(kind), "{kind:?}");
        assert!(!StdoutMode::Silent.shows(kind), "{kind:?}");
    }
    assert!(dm.shows(DmBody) && dm.shows(Footnote));
    assert!(!dm.shows(Display) && !dm.shows(Heartbeat));
}

#[test]
fn footnote_scope_prints_in_dm_only_mode_without_switching_the_mode() {
    let _lock = lock();
    let _log = crate::output::STDOUT_LOG_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::output::set_stdout_log_path(None);
    let dm = StdoutMode::DmOnly { markdown: false };
    set_stdout_mode(dm);
    crate::output::enable_stdout_capture();
    crate::output::print_stdout_display_line("plain");
    let seen_mode = super::print_as_footnotes(|| {
        crate::output::print_stdout_display_line("footnote");
        stdout_mode()
    });
    crate::output::print_stdout_display_line("plain again");
    let shown = crate::output::take_captured_stdout();
    set_stdout_mode(StdoutMode::Normal);
    assert_eq!(seen_mode, dm);
    assert_eq!(shown, "footnote");
}
