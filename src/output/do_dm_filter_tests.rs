use super::feed_do_dm_reply;
use crate::output::{DM_END, DM_START};
use crate::output::{
    StdoutMode, do_dm_stdout_mode, enable_stdout_capture, set_do_dm_stdout_mode, set_stdout_mode,
    take_captured_stdout,
};
use crate::sync_recover::MutexExt;

fn with_dm_capture(f: impl FnOnce()) -> String {
    let _dm = crate::output::DO_DM_TEST_LOCK.lock_recover();
    set_do_dm_stdout_mode(true);
    enable_stdout_capture();
    f();
    let out = take_captured_stdout();
    set_do_dm_stdout_mode(false);
    out
}
fn extracts_body_between_fences_and_ignores_text_outside_fences() {
    {
        let out = with_dm_capture(|| {
            feed_do_dm_reply(&format!("{DM_START}\nhello\n{DM_END}\n"));
        });
        assert_eq!(out, "hello");
    }
    {
        let out = with_dm_capture(|| {
            feed_do_dm_reply("noise\n");
            feed_do_dm_reply(&format!("{DM_START}\nonly\n{DM_END}\n"));
        });
        assert_eq!(out, "only");
    }
}

fn mode_off_is_noop() {
    let _dm = crate::output::DO_DM_TEST_LOCK.lock_recover();
    set_do_dm_stdout_mode(false);
    enable_stdout_capture();
    feed_do_dm_reply(&format!("{DM_START}\nz\n{DM_END}\n"));
    assert!(take_captured_stdout().is_empty());
    assert!(!do_dm_stdout_mode());
}

fn multibyte_text_around_and_inside_a_dm_is_kept() {
    let out = with_dm_capture(|| {
        feed_do_dm_reply(&format!(
            "report it clearly—prefer a café 日本語\n{DM_START}\nline—one\nline—two\n{DM_END}\n"
        ));
    });
    assert_eq!(out, "line—one\nline—two");
}

fn rejects_same_line_start_and_end() {
    let out = with_dm_capture(|| {
        feed_do_dm_reply(&format!("{DM_START} hello {DM_END}\n"));
        feed_do_dm_reply(&format!("{DM_START}\nreal\n{DM_END}\n"));
    });
    assert_eq!(out, "real");
}

fn rejects_non_alone_marker_forms() {
    let out = with_dm_capture(|| {
        feed_do_dm_reply(&format!("x{DM_START}\nnope\n{DM_END}\n"));
        feed_do_dm_reply(&format!("{DM_START}x\nnope\n{DM_END}\n"));
        feed_do_dm_reply(&format!("{DM_START}\nsee {DM_END}\n{DM_END}\n"));
        feed_do_dm_reply(&format!("{DM_START}\nalone\n{DM_END}\n"));
    });
    assert_eq!(out, format!("see {DM_END}\nalone"));
}
#[test]
fn accepts_markers_with_surrounding_whitespace_and_a_reply_without_final_newline() {
    {
        let out = with_dm_capture(|| {
            feed_do_dm_reply(&format!("  {DM_START}\r\nspaced\n {DM_END} \n"));
        });
        assert_eq!(out, "spaced");
    }
    {
        let out = with_dm_capture(|| {
            feed_do_dm_reply(&format!("{DM_START}\nno final newline\n{DM_END}"));
        });
        assert_eq!(out, "no final newline");
    }
}

#[test]
#[allow(unsafe_code)]
fn markdown_dm_renders_termimad_on_stdout() {
    let _env_lock = crate::test_support::test_utils::test_env_lock();
    let _stdout = crate::output::STDOUT_LOG_TEST_LOCK.lock_recover();
    let _dm = crate::output::DO_DM_TEST_LOCK.lock_recover();
    let _saved_prev = crate::test_support::test_utils::SavedEnvVars::capture(&["NO_COLOR"]);
    unsafe {
        std::env::remove_var("NO_COLOR");
    }
    crate::output::init_stdout_style_for_test(true);
    set_stdout_mode(StdoutMode::DmOnly { markdown: true });
    enable_stdout_capture();
    feed_do_dm_reply(&format!(
        "{DM_START}\n# Hello\n\n**bold** item\n\n| A | B |\n| --- | --- |\n| c | d |\n{DM_END}\n"
    ));
    let out = take_captured_stdout();
    set_do_dm_stdout_mode(false);
    let shown = crate::ansi_strip::strip_ansi_escapes(&out);
    assert!(shown.contains("Hello"), "{shown}");
    assert!(
        shown.contains("bold") && !shown.contains("**bold**"),
        "{shown}"
    );
    assert!(shown.contains('┌'), "{shown}");
    assert!(!shown.contains("| --- |"), "{shown}");
}

fn rejects_start_and_body_on_one_line() {
    let out = with_dm_capture(|| {
        feed_do_dm_reply(&format!("{DM_START} hello\n{DM_END}\n"));
        feed_do_dm_reply(&format!("{DM_START}\nok\n{DM_END}\n"));
    });
    assert_eq!(out, "ok");
}

#[test]
fn merged_extracts_body_between_fences_and_ignores_text_outside_fences() {
    extracts_body_between_fences_and_ignores_text_outside_fences();
    mode_off_is_noop();
    multibyte_text_around_and_inside_a_dm_is_kept();
    rejects_same_line_start_and_end();
    rejects_non_alone_marker_forms();
    rejects_start_and_body_on_one_line();
}

#[test]
fn a_dm_quoted_inside_a_code_fence_is_not_shown_and_fences_inside_a_dm_are_kept() {
    let out = with_dm_capture(|| {
        feed_do_dm_reply(&format!("~~~\n```\n{DM_START}\nquoted\n{DM_END}\n~~~\n"));
        feed_do_dm_reply(&format!("{DM_START}\n```\ncode\n```\n{DM_END}\n"));
        feed_do_dm_reply(&format!("{DM_START}\nafter\n{DM_END}\n"));
    });
    assert!(!out.contains("quoted"), "{out:?}");
    assert!(out.contains("code"), "{out:?}");
    assert!(out.contains("after"), "{out:?}");
}

#[test]
fn an_unclosed_code_fence_in_one_reply_does_not_hide_dms_in_later_replies() {
    let out = with_dm_capture(|| {
        feed_do_dm_reply("```text\nunclosed block\n");
        feed_do_dm_reply(&format!("{DM_START}\nreal dm\n{DM_END}\n"));
    });
    assert_eq!(out, "real dm");
}

#[test]
fn an_unclosed_dm_in_one_reply_does_not_show_text_of_later_replies() {
    let out = with_dm_capture(|| {
        feed_do_dm_reply(&format!("{DM_START}\ntruncated dm\n"));
        feed_do_dm_reply("ordinary reply text, not a DM\n");
    });
    assert_eq!(out, "");
}

#[test]
fn stdout_shows_the_same_dms_as_the_on_emit_parser_reply_by_reply() {
    let replies = [
        format!("```\n{DM_START}\nquoted\n{DM_END}\n"),
        format!("{DM_START}\nfirst\n\n{DM_END}\n{DM_START}\n"),
        format!("text\n{DM_START}\nsecond\n{DM_END}"),
        "~~~\nopen\n".to_string(),
        format!("{DM_START}\nthird\nmore\n{DM_END}\n"),
    ];
    let expected: Vec<String> = replies
        .iter()
        .flat_map(|reply| super::super::dm_attachment::completed_direct_messages(reply))
        .map(|message| message.body)
        .collect();
    assert_eq!(expected, ["first", "second", "third\nmore"]);
    let out = with_dm_capture(|| replies.iter().for_each(|reply| feed_do_dm_reply(reply)));
    assert_eq!(out, expected.join("\n"));
}
