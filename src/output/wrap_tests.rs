use super::{
    LineWrapStyle, char_display_cell, columns_from_env, columns_from_tty, line_wrap_for_prefix_len,
    line_wrap_meta_tagged_plain, line_wrap_meta_tagged_stdout, stderr_allows_log_word_wrap,
    stderr_line_wrap_meta, stdout_allows_log_word_wrap, stdout_line_wrap_meta, terminal_columns,
    wrap_words_bounded, wrap_words_single_line_no_newlines,
};

#[test]
fn wrap_fits_short_line_single_segment_and_wrap_does_not_merge_words_across_line_breaks() {
    {
        let v = wrap_words_bounded(72, "hello world");
        assert_eq!(v, vec!["hello world"]);
    }
    {
        let v = wrap_words_bounded(40, "aa bb\ncc dd");
        assert_eq!(v, vec!["aa bb", "cc dd"]);
    }
}
#[test]
fn wrap_splits_at_word_boundary_and_wrap_preserves_repeated_spaces() {
    {
        let v = wrap_words_bounded(10, "one two three four five");
        assert!(
            v.iter()
                .all(|s| unicode_width::UnicodeWidthStr::width(s.as_str()) <= 10)
        );
        assert_eq!(v.concat(), "one two three four five");
    }
    {
        let v = wrap_words_bounded(6, "aa  bb  cc");
        assert_eq!(v, vec!["aa  ", "bb  cc"]);
        assert_eq!(v.concat(), "aa  bb  cc");
    }
}
#[test]
fn wrap_preserves_leading_indent_and_long_word_splits_by_chars() {
    {
        let v = wrap_words_bounded(8, "    code block");
        assert_eq!(v, vec!["    ", "code ", "block"]);
        assert_eq!(v.concat(), "    code block");
    }
    {
        let w = "a".repeat(25);
        let v = wrap_words_bounded(10, &w);
        assert_eq!(v.len(), 3);
        assert!(
            v.iter()
                .all(|s| unicode_width::UnicodeWidthStr::width(s.as_str()) <= 10)
        );
        assert_eq!(v.concat(), w);
    }
}

#[test]
fn wrap_splits_wide_emoji_by_display_width() {
    let cell = "😀";
    assert_eq!(unicode_width::UnicodeWidthStr::width(cell), 2);
    let line = [cell; 6].join("");
    let v = wrap_words_bounded(10, &line);
    assert!(
        v.len() >= 2,
        "six width-2 cells exceed width 10, expected multiple segments: {v:?}"
    );
    assert!(
        v.iter()
            .all(|s| unicode_width::UnicodeWidthStr::width(s.as_str()) <= 10),
        "{v:?}"
    );
    assert_eq!(v.concat(), line);
}

#[allow(unsafe_code)]
#[test]
fn terminal_columns_env_override() {
    let _env_lock = crate::test_support::test_utils::test_env_lock();
    let _saved_prev = crate::test_support::test_utils::SavedEnvVars::capture(&["COLUMNS"]);
    unsafe {
        std::env::set_var("COLUMNS", "100");
    }
    assert_eq!(columns_from_env(), Some(100));
    assert_eq!(terminal_columns(), 100);
    assert!(stdout_allows_log_word_wrap());
    assert!(stderr_allows_log_word_wrap());
}

#[test]
#[allow(unsafe_code)]
fn long_line_wraps_when_valid_columns_env_set() {
    let _env_lock = crate::test_support::test_utils::test_env_lock();
    let _saved_prev = crate::test_support::test_utils::SavedEnvVars::capture(&["COLUMNS"]);
    let long = "x".repeat(400);
    unsafe {
        std::env::set_var("COLUMNS", "40");
    }
    let (_max, wrap) = stdout_line_wrap_meta("malvin", &long);
    assert!(
        stdout_allows_log_word_wrap() && wrap,
        "COLUMNS set should allow wrapping a long line even when stdout is not a TTY"
    );
}

#[test]
fn line_wrap_meta_exercises_remaining_helpers() {
    let (max, _) = line_wrap_for_prefix_len(8, "hello world", true);
    assert!(max > 0);
    let v = wrap_words_single_line_no_newlines(20, "hello world");
    assert_eq!(v, vec!["hello world"]);
    assert_eq!(char_display_cell('a'), 1);
    let (tag_max, _) = line_wrap_meta_tagged_stdout(
        "malvin",
        "line",
        LineWrapStyle {
            allow_word_wrap: true,
            use_color: false,
        },
    );
    assert!(tag_max > 0);
    let (pmax, _) = line_wrap_meta_tagged_plain("t", "who", "line", true);
    assert!(pmax > 0);
    let (smax, _) = stderr_line_wrap_meta("t", "w", "line");
    assert!(smax > 0);
    let _ = columns_from_tty();
}

fn terminal_end_column(start: usize, text: &str) -> usize {
    text.chars().fold(start, |col, ch| {
        if ch == '\t' {
            (col / 8 + 1) * 8
        } else {
            col + unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0)
        }
    })
}

#[test]
#[allow(unsafe_code)]
fn lines_with_tabs_never_run_past_the_terminal_edge() {
    let _env_lock = crate::test_support::test_utils::test_env_lock();
    let _saved_prev = crate::test_support::test_utils::SavedEnvVars::capture(&["COLUMNS"]);
    unsafe {
        std::env::set_var("COLUMNS", "80");
    }
    let short_with_many_tabs = format!("{}end", "x\t".repeat(10));
    let long_with_indent_tabs = format!("\t\t\t{}", "word ".repeat(20));
    for prefix in [0usize, 13, 30] {
        for line in [
            short_with_many_tabs.as_str(),
            long_with_indent_tabs.as_str(),
        ] {
            let (max, wrap) = line_wrap_for_prefix_len(prefix, line, true);
            let segments = if wrap {
                wrap_words_bounded(max, line)
            } else {
                vec![line.to_string()]
            };
            for seg in &segments {
                let end = terminal_end_column(prefix, seg);
                assert!(
                    end <= 80,
                    "prefix {prefix}: segment {seg:?} ends at column {end}, past 80 ({segments:?})"
                );
            }
            let visible = |s: &str| s.split_whitespace().collect::<String>();
            assert_eq!(visible(&segments.concat()), visible(line), "text was lost");
        }
    }
}
