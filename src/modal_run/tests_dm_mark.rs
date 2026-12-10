use super::remote_output::{RemoteLines, Stream};
use crate::sync_recover::MutexExt;

#[test]
fn relay_runs_the_hook_from_the_mark_and_keeps_the_mark_off_stdout() {
    let _guard = crate::output::STDOUT_LOG_TEST_LOCK.lock_recover();
    let _dm = crate::output::DO_DM_TEST_LOCK.lock_recover();
    crate::output::set_stdout_log_path(None);
    let dir = tempfile::tempdir().expect("temp");
    let out = dir.path().join("body");
    let template = format!("cat > '{}'", out.display());
    crate::output::set_do_dm_stdout_mode(true);
    crate::output::enable_stdout_capture();
    crate::output::clear_captured_stderr_lines();
    let mut lines = RemoteLines::default();
    let mark = crate::output::mark_line("from modal");
    crate::output::with_dm_on_emit(&template, None, || {
        lines.push(Stream::Stdout, &format!("visible\n{mark}\n"));
        lines.push(Stream::Stdout, "__MALVIN_DM_EMIT__zz\n");
    });
    let shown = crate::ansi_strip::strip_ansi_escapes(&crate::output::take_captured_stdout());
    let err = crate::output::take_captured_stderr_lines();
    crate::output::set_do_dm_stdout_mode(false);
    assert_eq!(shown, "visible");
    assert_eq!(std::fs::read_to_string(out).expect("body"), "from modal");
    assert!(
        err.iter()
            .any(|line| line.contains("broken end-of-DM mark")),
        "{err:?}"
    );
}
